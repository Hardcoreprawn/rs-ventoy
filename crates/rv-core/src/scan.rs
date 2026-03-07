use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Iso,
    Img,
    Wim,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaCandidate {
    pub path: PathBuf,
    pub kind: MediaKind,
    pub size_bytes: u64,
}

pub fn classify_kind(path: &Path) -> MediaKind {
    match path
        .extension()
        .and_then(|x| x.to_str())
        .map(|x| x.to_ascii_lowercase())
        .as_deref()
    {
        Some("iso") => MediaKind::Iso,
        Some("img") => MediaKind::Img,
        Some("wim") => MediaKind::Wim,
        _ => MediaKind::Unknown,
    }
}

pub fn scan_media(root: &Path) -> std::io::Result<Vec<MediaCandidate>> {
    let mut candidates = Vec::new();
    walk(root, &mut candidates)?;

    candidates.retain(|c| c.kind != MediaKind::Unknown);
    candidates.sort_by(|a, b| a.path.cmp(&b.path));

    Ok(candidates)
}

fn walk(dir: &Path, out: &mut Vec<MediaCandidate>) -> std::io::Result<()> {
    if !dir.exists() {
        return Ok(());
    }

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            walk(&path, out)?;
            continue;
        }

        let kind = classify_kind(&path);
        let size_bytes = entry.metadata()?.len();
        out.push(MediaCandidate {
            path,
            kind,
            size_bytes,
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{classify_kind, scan_media, MediaKind};
    use std::fs;
    use std::path::Path;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn classify_known_extensions_case_insensitive() {
        assert_eq!(classify_kind(Path::new("foo.ISO")), MediaKind::Iso);
        assert_eq!(classify_kind(Path::new("bar.img")), MediaKind::Img);
        assert_eq!(classify_kind(Path::new("baz.Wim")), MediaKind::Wim);
    }

    #[test]
    fn classify_unknown_extension() {
        assert_eq!(classify_kind(Path::new("foo.txt")), MediaKind::Unknown);
        assert_eq!(classify_kind(Path::new("foo")), MediaKind::Unknown);
    }

    #[test]
    fn scan_returns_sorted_supported_candidates() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time before epoch")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("rv_scan_test_{unique}"));
        let nested = root.join("nested");

        fs::create_dir_all(&nested).expect("create test dirs");
        fs::write(root.join("b.iso"), b"iso").expect("write b.iso");
        fs::write(root.join("skip.txt"), b"txt").expect("write skip.txt");
        fs::write(nested.join("a.img"), b"img").expect("write a.img");

        let candidates = scan_media(&root).expect("scan media");
        let listed: Vec<String> = candidates
            .into_iter()
            .map(|c| c.path.file_name().unwrap().to_string_lossy().to_string())
            .collect();

        assert_eq!(listed, vec!["b.iso".to_string(), "a.img".to_string()]);

        fs::remove_dir_all(&root).expect("cleanup test dir");
    }
}
