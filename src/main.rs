use std::{
    fs,
    io::{BufReader, BufWriter},
    path::{Path, PathBuf},
};

use clap::Parser;
use glam::U8Vec4;
use image::{
    DynamicImage, GenericImageView, GrayImage, Rgba,
    codecs::png::{PngDecoder, PngEncoder},
};
use miette::{EyreContext, GraphicalReportHandler, Report};
use miette::{IntoDiagnostic, miette};
use rayon::iter::{IntoParallelIterator, IntoParallelRefIterator, ParallelIterator};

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

fn main() -> miette::Result<()> {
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
            let (w, h) = img.dimensions();
            let new_img = {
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

                DynamicImage::ImageLuma8(GrayImage::from_vec(w, h, new_img).ok_or_else(|| {
                    miette!(
                        "computed luma buffer is not big enough: expected {}, got {}",
                        w * h,
                        new_img_len
                    )
                })?)
            };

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

fn find_closest_color_in_clut(pixel: Rgba<u8>, clut: &DynamicImage) -> (u32, u32) {
    let pixel = U8Vec4::from_array(pixel.0);
    if pixel.w == 0 {
        return (0, 0);
    }

    let (w, h) = clut.dimensions();
    let closest = (0..h)
        .into_par_iter()
        .flat_map(|y| {
            (0..w).into_par_iter().map(move |x| {
                let color = clut.get_pixel(x, y);
                let color = U8Vec4::from_array(color.0);
                (color.chebyshev_distance(pixel), (x, y))
            })
        })
        .max_by(|(dist_a, _), (dist_b, _)| dist_a.cmp(dist_b));
    match closest {
        Some((_, uv)) => uv,
        None => (0, 0), // first pixel in clut is transparency
    }
}
