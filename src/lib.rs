#![feature(portable_simd)]

use core::simd::Simd;
use std::{
    fs,
    io::{BufReader, BufWriter},
    path::{Path, PathBuf},
    simd::{cmp::SimdPartialOrd, num::SimdUint},
};

use clap::Parser;
use glam::Vec3A;
use image::{
    DynamicImage, GenericImageView, GrayImage, Pixel, Rgba,
    codecs::png::{PngDecoder, PngEncoder},
};
use miette::{IntoDiagnostic, miette};
use rayon::{
    iter::{
        IndexedParallelIterator, IntoParallelRefIterator, IntoParallelRefMutIterator,
        ParallelIterator,
    },
    slice::ParallelSlice,
};

#[derive(Debug, Parser)]
struct CliArgs {
    #[command(subcommand)]
    cmd: Subcommand,
}

#[derive(clap::Args, Debug)]
struct CommonArgs {
    /// overwrite file instead of creating a new one
    #[arg(short('w'))]
    overwrite: bool,
    #[arg(short('r'))]
    recursive: bool,
    /// path of output files
    #[arg(short('o'))]
    output: Vec<PathBuf>,
    /// inputs
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    paths: Vec<PathBuf>,
}

#[derive(clap::Subcommand, Debug)]
enum Subcommand {
    Color8(Color8Cmd),
    Gray8(GrayCmd),
    Gray1(GrayCmd),
}

#[derive(clap::Args, Debug)]
struct Color8Cmd {
    /// path to the clut png file. generate with aseprite
    #[arg(short('c'))]
    clut: PathBuf,
    #[command(flatten)]
    args: CommonArgs,
}

#[derive(clap::Args, Debug)]
struct GrayCmd {
    #[command(flatten)]
    args: CommonArgs,
}

pub fn run_pngidx() -> miette::Result<()> {
    let cli = CliArgs::parse();

    match cli.cmd {
        Subcommand::Color8(cmd) => {
            let clut = read_png(&cmd.clut)?;
            process_files(&cmd.args.paths, &cmd.args, |img| {
                rgba8_to_luma8_indexed(img, &clut)
            })?;
        }
        Subcommand::Gray8(cmd) => {
            process_files(&cmd.args.paths, &cmd.args, |img| {
                rgba8_to_luma8_grayscale(img)
            })?;
        }
        Subcommand::Gray1(cmd) => {
            process_files(&cmd.args.paths, &cmd.args, rgba8_to_luma8_gray1)?;
        }
    }
    Ok(())
}

fn process_files(
    paths: &[PathBuf],
    args: &CommonArgs,
    fun: impl Send + Sync + Fn(&DynamicImage) -> miette::Result<DynamicImage>,
) -> miette::Result<()> {
    paths
        .par_iter()
        .enumerate()
        .try_for_each(|(idx, img_path)| -> miette::Result<()> {
            if img_path.is_dir() {
                match args.recursive {
                    false => {
                        eprintln!("skipped {}, is directory.", img_path.display());
                        return Ok(());
                    }
                    true => todo!("recursive flag"),
                }
            }

            let img = match read_png(img_path) {
                Ok(img) => img,
                Err(error) => {
                    println!("{error:?}");
                    return Ok(());
                }
            };
            let new_img = fun(&img)?;

            let path = match (args.overwrite, args.output.get(idx)) {
                (_, Some(output)) => output,
                (true, None) => img_path,
                (false, None) => &img_path
                    .with_extension("")
                    .with_added_extension("indexed")
                    .with_added_extension("png"),
            };
            let res_file = fs::File::create(path).into_diagnostic()?;
            let res_file = BufWriter::new(res_file);
            let encoder = PngEncoder::new(res_file);
            new_img.write_with_encoder(encoder).into_diagnostic()?;

            Ok(())
        })?;

    Ok(())
}

fn read_png(path: &Path) -> miette::Result<DynamicImage> {
    let img =
        fs::File::open(path).map_err(|err| miette!("failed to open {}: {err}", path.display()))?;
    let img = BufReader::new(img);
    let img = PngDecoder::new(img).map_err(|err| miette!("failed to create png decoder: {err}"))?;
    DynamicImage::from_decoder(img).into_diagnostic()
}

pub fn find_closest_color_in_clut(alpha: u8, pixel: Vec3A, clut: &DynamicImage) -> (u32, u32) {
    if alpha == 0 {
        return (0, 0);
    }

    let (w, _) = clut.dimensions();
    let closest = clut
        .as_bytes()
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .map(|(idx, bytes)| {
            // assert!(bytes.len() == 4);
            let idx = idx as u32;
            let x = idx.wrapping_rem(w);
            let y = idx.wrapping_div(w);
            let color = Vec3A::from_array([bytes[0] as f32, bytes[1] as f32, bytes[2] as f32]);
            (color.distance_squared(pixel), (x, y))
        })
        .min_by(|(dist_a, _), (dist_b, _)| {
            dist_a
                .partial_cmp(dist_b)
                .unwrap_or(std::cmp::Ordering::Greater)
        });
    match closest {
        Some((_, uv)) => uv,
        None => (0, 0), // first pixel in clut is transparency
    }
}

pub fn rgba8_to_luma8_indexed(
    img: &DynamicImage,
    clut: &DynamicImage,
) -> miette::Result<DynamicImage> {
    let (w, h) = img.dimensions();

    let img = &img;
    let clut = &clut;
    let mut new_img = vec![0u8; (w * h) as usize];

    img.as_bytes()
        .par_chunks_exact(4)
        .zip(new_img.par_iter_mut())
        .for_each(|(src, dest)| {
            let pixel = Vec3A::from_array([src[0] as f32, src[1] as f32, src[2] as f32]);
            let (x, y) = find_closest_color_in_clut(src[3], pixel, clut);
            let coord = (((x & 0xf) as u8) << 4) | ((y & 0xf) as u8);
            *dest = coord;
        });
    let new_img_len = new_img.len();

    let img = DynamicImage::ImageLuma8(GrayImage::from_vec(w, h, new_img).ok_or_else(|| {
        miette!(
            "computed luma buffer is not big enough: expected {}, got {}",
            w * h,
            new_img_len
        )
    })?);

    Ok(img)
}

pub fn rgba8_to_luma8_grayscale(img: &DynamicImage) -> miette::Result<DynamicImage> {
    let (w, h) = img.dimensions();

    let img = img.as_bytes();
    let mut new_img = vec![0u8; (w * h) as usize];

    let (chunks, _) = img.as_chunks::<4>();
    for (chunk, dest) in chunks.iter().zip(new_img.iter_mut()) {
        let gray = Simd::<u8, 3>::from_slice(chunk).cast::<u16>().reduce_sum() / 3;
        *dest = gray as u8;
    }

    let new_img_len = new_img.len();
    let img = DynamicImage::ImageLuma8(GrayImage::from_vec(w, h, new_img).ok_or_else(|| {
        miette!(
            "computed luma buffer is not big enough: expected {}, got {}",
            w * h,
            new_img_len
        )
    })?);

    Ok(img)
}

/// converts rgba8 to black or white then packs 8 texels into one pixel of a luma8 texture.
/// input texture width must be divisible by 8.
pub fn rgba8_to_luma8_gray1(img: &DynamicImage) -> miette::Result<DynamicImage> {
    let (w, h) = img.dimensions();

    if !w.is_multiple_of(8) {
        return Err(miette!("input texture must be divisible by 8: got {w}"));
    }

    let img = img.as_bytes();
    let mut new_img = vec![0u8; ((w / 8) * h) as usize];

    const CHUNK: usize = 4 * 8;

    let (chunks, _) = img.as_chunks::<CHUNK>();
    for (chunk, dest) in chunks.iter().zip(new_img.iter_mut()) {
        let mut value = 0u8;
        for (i, pixel) in chunk.as_chunks::<4>().0.iter().enumerate() {
            let mask = Simd::<u8, 3>::from_slice(pixel).simd_gt(Simd::splat(0));
            let set = mask.any();

            value |= (set as u8) << i;
        }

        *dest = value;
    }

    let new_img_len = new_img.len();
    let img =
        DynamicImage::ImageLuma8(GrayImage::from_vec(w / 8, h, new_img).ok_or_else(|| {
            miette!(
                "computed luma buffer is not big enough: expected {}, got {}",
                w / 8 * h,
                new_img_len
            )
        })?);

    Ok(img)
}
