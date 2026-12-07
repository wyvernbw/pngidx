use glam::Vec3A;
use gungraun::prelude::*;
use image::{DynamicImage, ImageBuffer, Rgba, codecs::png::PngDecoder};
use pngidx::{
    find_closest_color_in_clut, rgba8_to_luma8_gray1, rgba8_to_luma8_grayscale,
    rgba8_to_luma8_indexed,
};
use std::{hint::black_box, io::Cursor};

static CLUT: &[u8] = include_bytes!("../assets/walk-turn.clut.png");
static SPRITESHEET: &[u8] = include_bytes!("../assets/walk-turn.spritesheet.png");

fn create_clut() -> DynamicImage {
    DynamicImage::ImageRgba8(ImageBuffer::from_vec(16, 16, CLUT.to_vec()).unwrap())
}
fn create_spritesheet() -> DynamicImage {
    let decoder = PngDecoder::new(Cursor::new(SPRITESHEET)).expect("failed to create decoder");
    DynamicImage::from_decoder(decoder).expect("failed to decode png")
}

#[library_benchmark]
#[bench::long(255, Vec3A::splat(128.0), create_clut())]
fn bench_find_closest_color_in_clut(alpha: u8, pixel: Vec3A, clut: DynamicImage) -> (u32, u32) {
    black_box(find_closest_color_in_clut(
        black_box(alpha),
        black_box(pixel),
        black_box(&clut),
    ))
}

#[library_benchmark]
#[bench::long(create_spritesheet(), create_clut())]
fn bench_rgba8_to_luma8_indexed(
    spritesheet: DynamicImage,
    clut: DynamicImage,
) -> miette::Result<DynamicImage> {
    black_box(rgba8_to_luma8_indexed(
        black_box(&spritesheet),
        black_box(&clut),
    ))
}

#[library_benchmark]
#[bench::long(create_spritesheet())]
fn bench_rgba8_to_luma8_grayscale(spritesheet: DynamicImage) -> miette::Result<DynamicImage> {
    black_box(rgba8_to_luma8_grayscale(black_box(&spritesheet)))
}

#[library_benchmark]
#[bench::long(create_spritesheet())]
fn bench_rgba8_to_luma8_gray1(spritesheet: DynamicImage) -> miette::Result<DynamicImage> {
    black_box(rgba8_to_luma8_gray1(black_box(&spritesheet)))
}

library_benchmark_group!(
    name = bench,
    benchmarks = [
        bench_find_closest_color_in_clut,
        bench_rgba8_to_luma8_indexed,
        // cannot bench this because current valgrind doesnt support the simd instructions
        // required.
        // bench_rgba8_to_luma8_grayscale,
        bench_rgba8_to_luma8_gray1
    ]
);

main!(library_benchmark_groups = bench);
