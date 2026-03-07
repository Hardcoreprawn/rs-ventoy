use criterion::{criterion_group, criterion_main, Criterion};
use rv_core::scan_media;
use std::path::Path;

fn scan_fixture_benchmark(c: &mut Criterion) {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scan/basic");

    c.bench_function("scan_fixture_basic", |b| {
        b.iter(|| {
            let items = scan_media(&fixture_root).expect("scan fixture root");
            std::hint::black_box(items.len());
        });
    });
}

criterion_group!(benches, scan_fixture_benchmark);
criterion_main!(benches);
