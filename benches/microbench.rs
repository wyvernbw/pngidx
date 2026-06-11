use gungraun::prelude::*;
use image::{DynamicImage, ImageBuffer, Rgba};
use pngidx::find_closest_color_in_clut;
use std::hint::black_box;

static CLUT: &[u8] = include_bytes!("../assets/walk-turn.clut.png");
static SPRITESHEET: &[u8] = include_bytes!("../assets/walk-turn.spritesheet.png");

fn create_clut() -> DynamicImage {
    DynamicImage::ImageRgba8(ImageBuffer::from_vec(16, 16, CLUT.to_vec()).unwrap())
}

#[library_benchmark]
#[bench::long(Rgba::<u8>::from([124; 4]), create_clut())]
fn bench_find_closest_color_in_clut(pixel: Rgba<u8>, clut: DynamicImage) -> (u32, u32) {
    black_box(find_closest_color_in_clut(
        black_box(pixel),
        black_box(&clut),
    ))
}

library_benchmark_group!(name = bench, benchmarks = bench_find_closest_color_in_clut);

main!(library_benchmark_groups = bench);
