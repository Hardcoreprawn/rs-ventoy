use rv_core::{scan_media, MediaKind};
use std::path::Path;

#[test]
fn fixture_scan_returns_expected_supported_files_in_sorted_order() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scan/basic");
    let items = scan_media(&root).expect("scan fixtures");

    let summary: Vec<(String, MediaKind)> = items
        .into_iter()
        .map(|item| {
            (
                item.path
                    .strip_prefix(&root)
                    .expect("relative fixture path")
                    .to_string_lossy()
                    .to_string(),
                item.kind,
            )
        })
        .collect();

    assert_eq!(
        summary,
        vec![
            ("nested/alpine.img".to_string(), MediaKind::Img),
            ("nested/boot.wim".to_string(), MediaKind::Wim),
            ("ubuntu.iso".to_string(), MediaKind::Iso),
        ]
    );
}
