use std::{
    fs,
    io::{BufReader, BufWriter},
    path::{Path, PathBuf},
};

use clap::Parser;
use glam::{U8Vec4, Vec3A};
use image::{
    DynamicImage, GenericImageView, GrayImage, Rgba,
    codecs::png::{PngDecoder, PngEncoder},
};
use miette::{IntoDiagnostic, miette};
use rayon::{
    iter::{
        IndexedParallelIterator, IntoParallelIterator, IntoParallelRefIterator, ParallelIterator,
    },
    slice::ParallelSlice,
};

#[derive(Debug, Parser)]
struct CliArgs {
    #[arg(short('c'))]
    clut: PathBuf,
    #[arg(short('w'))]
    overwrite: bool,
    #[arg(short('r'))]
    recursive: bool,
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    paths: Vec<PathBuf>,
}

pub fn run_pngidx() -> miette::Result<()> {
    let cli = CliArgs::parse();

    let clut = read_png(&cli.clut)?;

    cli.paths
        .par_iter()
        .try_for_each(|img_path| -> miette::Result<()> {
            if img_path.is_dir() {
                match cli.recursive {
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
            let new_img = process_image(&img, &clut)?;

            let path = match cli.overwrite {
                true => img_path,
                false => &img_path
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

pub fn find_closest_color_in_clut(pixel: Rgba<u8>, clut: &DynamicImage) -> (u32, u32) {
    if pixel.0[3] == 0 {
        return (0, 0);
    }
    let pixel = Vec3A::from_array([pixel.0[0] as f32, pixel.0[1] as f32, pixel.0[2] as f32]);

    let (w, _) = clut.dimensions();
    let closest = clut
        .as_bytes()
        .chunks_exact(4)
        .enumerate()
        .map(|(idx, bytes)| {
            assert!(bytes.len() == 4);
            let idx = idx as u32;
            let x = idx.wrapping_rem(w);
            let y = idx.wrapping_div(w);
            let color = Vec3A::from_array([bytes[0] as f32, bytes[1] as f32, bytes[2] as f32]);
            (color.distance(pixel), (x, y))
        })
        .max_by(|(dist_a, _), (dist_b, _)| {
            dist_a
                .partial_cmp(dist_b)
                .unwrap_or(std::cmp::Ordering::Less)
        });
    match closest {
        Some((_, uv)) => uv,
        None => (0, 0), // first pixel in clut is transparency
    }
}

pub fn process_image(img: &DynamicImage, clut: &DynamicImage) -> miette::Result<DynamicImage> {
    let (w, h) = img.dimensions();
    let img = &img;
    let clut = &clut;
    let new_img = (0..h)
        .into_par_iter()
        .flat_map(|y| {
            (0..w).into_par_iter().map(move |x| {
                let pixel = img.get_pixel(x, y);
                let (x, y) = find_closest_color_in_clut(pixel, clut);
                (((x & 0xf) as u8) << 4) | ((y & 0xf) as u8)
            })
        })
        .collect::<Vec<u8>>();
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
