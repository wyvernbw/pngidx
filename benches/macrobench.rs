use std::{hint::black_box, io::Cursor};

use criterion::{Criterion, criterion_group, criterion_main};
use image::{DynamicImage, ImageBuffer, codecs::png::PngDecoder};
use pngidx::{rgba8_to_luma8_gray1, rgba8_to_luma8_grayscale, rgba8_to_luma8_indexed};

static CLUT: &[u8] = include_bytes!("../assets/walk-turn.clut.png");
static SPRITESHEET: &[u8] = include_bytes!("../assets/walk-turn.spritesheet.png");

fn criterion_benchmark(c: &mut Criterion) {
    let clut = DynamicImage::ImageRgba8(ImageBuffer::from_vec(16, 16, CLUT.to_vec()).unwrap());
    let decoder = PngDecoder::new(Cursor::new(SPRITESHEET)).expect("failed to create decoder");
    let spritesheet = DynamicImage::from_decoder(decoder).expect("failed to decode png");

    c.benchmark_group("process_image")
        .sample_size(10)
        .bench_function("rgba8_to_luma8_indexed", |b| {
            b.iter(|| {
                rgba8_to_luma8_indexed(black_box(&clut), black_box(&spritesheet))
                    .expect("bench failed");
            });
        })
        .bench_function("rgba8_to_luma8_grayscale", |b| {
            b.iter(|| {
                rgba8_to_luma8_grayscale(black_box(&spritesheet)).expect("bench failed");
            });
        })
        .bench_function("rgba8_to_luma8_gray1", |b| {
            b.iter(|| {
                rgba8_to_luma8_gray1(black_box(&spritesheet)).expect("bench failed");
            });
        });
}

criterion_group!(benches, criterion_benchmark);
criterion_main!(benches);
