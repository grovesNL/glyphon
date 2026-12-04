use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache};
use criterion::{criterion_group, criterion_main, BatchSize, Criterion, SamplingMode};
use glyphon::{
    Cache, ColorMode, Resolution, TextArea, TextAtlas, TextBounds, TextRenderer, Viewport, Weight,
};
use std::hint;
use wgpu::{MultisampleState, PollType, TextureFormat};

mod state;

fn run_bench(ctx: &mut Criterion) {
    let mut group = ctx.benchmark_group("Prepare");
    group.noise_threshold(0.02);

    let state = state::State::new();

    // Set up text renderer
    let mut font_system = FontSystem::new();
    let mut swash_cache = SwashCache::new();
    let cache = Cache::new(&state.device);
    let mut viewport = Viewport::new(&state.device, &cache);
    let mut atlas = TextAtlas::with_color_mode(
        &state.device,
        &state.queue,
        &cache,
        TextureFormat::Bgra8Unorm,
        ColorMode::Web,
    );
    let mut text_renderer =
        TextRenderer::new(&mut atlas, &state.device, MultisampleState::default(), None);

    let attrs = Attrs::new()
        .family(Family::SansSerif)
        .weight(Weight::NORMAL);
    let shaping = Shaping::Advanced;
    viewport.update(
        &state.queue,
        Resolution {
            width: 1000,
            height: 1000,
        },
    );

    for (test_name, text_areas) in &[
        (
            "Latin - Single Text Area",
            vec![include_str!("../samples/latin.txt")],
        ),
        (
            "Arabic - Single Text Area",
            vec![include_str!("../samples/arabic.txt")],
        ),
        (
            "Latin - Many Text Areas",
            include_str!("../samples/latin.txt")
                .repeat(100)
                .split('\n')
                .collect(),
        ),
        (
            "Arabic - Many Text Areas",
            include_str!("../samples/arabic.txt")
                .repeat(20)
                .split('\n')
                .collect(),
        ),
    ] {
        let buffers: Vec<glyphon::Buffer> = text_areas
            .iter()
            .copied()
            .map(|s| {
                let mut text_buffer = Buffer::new(&mut font_system, Metrics::relative(1.0, 10.0));
                text_buffer.set_size(Some(20.0), None);
                text_buffer.set_text(s, &attrs, shaping, None);
                text_buffer.shape_until_scroll(&mut font_system, false);
                text_buffer
            })
            .collect();

        group.bench_function(*test_name, |b| {
            b.iter(|| {
                let text_areas: Vec<TextArea> = buffers
                    .iter()
                    .map(|b| TextArea {
                        buffer: b,
                        left: 0.0,
                        top: 0.0,
                        scale: 1.0,
                        bounds: TextBounds {
                            left: 0,
                            top: 0,
                            right: 0,
                            bottom: 1000,
                        },
                        default_color: Color::rgb(0, 0, 0),
                        custom_glyphs: &[],
                    })
                    .collect();

                hint::black_box(
                    text_renderer
                        .prepare(
                            &state.device,
                            &state.queue,
                            &mut font_system,
                            &mut atlas,
                            &viewport,
                            text_areas,
                            &mut swash_cache,
                        )
                        .unwrap(),
                );

                atlas.trim();
            })
        });
    }
    group.finish();
}

fn run_atlas_growth_bench(ctx: &mut Criterion) {
    let mut group = ctx.benchmark_group("Atlas Growth");
    group.noise_threshold(0.02);
    group.sample_size(20);
    group.sampling_mode(SamplingMode::Flat);

    let state = state::State::new();

    let mut font_system = FontSystem::new();
    let mut swash_cache = SwashCache::new();
    let cache = Cache::new(&state.device);
    let mut viewport = Viewport::new(&state.device, &cache);
    viewport.update(
        &state.queue,
        Resolution {
            width: 1000,
            height: 1000,
        },
    );

    let attrs = Attrs::new()
        .family(Family::SansSerif)
        .weight(Weight::NORMAL);

    // The same glyphs at many sizes, so that a fresh atlas has to grow several times.
    let buffers: Vec<glyphon::Buffer> = (2..=30)
        .map(|i| {
            let font_size = i as f32 * 5.0;
            let mut text_buffer =
                Buffer::new(&mut font_system, Metrics::new(font_size, font_size * 1.2));
            text_buffer.set_size(Some(1000.0), None);
            text_buffer.set_text(
                "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
                &attrs,
                Shaping::Advanced,
                None,
            );
            text_buffer.shape_until_scroll(&mut font_system, false);
            text_buffer
        })
        .collect();

    group.bench_function("Latin - Many Sizes", |b| {
        b.iter_batched(
            || {
                let mut atlas = TextAtlas::with_color_mode(
                    &state.device,
                    &state.queue,
                    &cache,
                    TextureFormat::Bgra8Unorm,
                    ColorMode::Web,
                );
                let text_renderer =
                    TextRenderer::new(&mut atlas, &state.device, MultisampleState::default(), None);
                (atlas, text_renderer)
            },
            |(mut atlas, mut text_renderer)| {
                let text_areas = buffers.iter().map(|b| TextArea {
                    buffer: b,
                    left: 0.0,
                    top: 0.0,
                    scale: 1.0,
                    bounds: TextBounds {
                        left: 0,
                        top: 0,
                        right: 1000,
                        bottom: 1000,
                    },
                    default_color: Color::rgb(0, 0, 0),
                    custom_glyphs: &[],
                });

                text_renderer
                    .prepare(
                        &state.device,
                        &state.queue,
                        &mut font_system,
                        &mut atlas,
                        &viewport,
                        text_areas,
                        &mut swash_cache,
                    )
                    .unwrap();

                // Include the GPU work (glyph uploads and atlas copies) in the measurement.
                state.queue.submit([]);
                state.device.poll(PollType::wait_indefinitely()).unwrap();

                (atlas, text_renderer)
            },
            BatchSize::PerIteration,
        )
    });
    group.finish();
}

criterion_group!(benches, run_bench, run_atlas_growth_bench);
criterion_main!(benches);
