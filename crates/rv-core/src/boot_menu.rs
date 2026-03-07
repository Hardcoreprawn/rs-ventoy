use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::scan::{scan_media, MediaCandidate, MediaKind};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IsoProfileConfig {
    pub name: String,
    pub filename_contains: Vec<String>,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootMenuConfig {
    pub timeout_seconds: u32,
    pub default_entry: u32,
    pub iso_profiles: Vec<IsoProfileConfig>,
    pub iso_fallback_lines: Vec<String>,
    pub img_lines: Vec<String>,
    pub wim_lines: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum BootMenuConfigError {
    #[error("failed to read boot menu config file: {path}")]
    ReadConfig {
        path: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse boot menu config JSON: {path}")]
    ParseConfig {
        path: std::path::PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("invalid boot menu config: {message}")]
    InvalidConfig { message: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootMenuEntry {
    pub title: String,
    pub media_path: String,
    pub kind: MediaKind,
    pub iso_profile_name: Option<String>,
}

pub fn default_boot_menu_config() -> BootMenuConfig {
    BootMenuConfig {
        timeout_seconds: 10,
        default_entry: 0,
        iso_profiles: vec![
            IsoProfileConfig {
                name: "ubuntu-like".to_string(),
                filename_contains: vec![
                    "ubuntu".to_string(),
                    "kubuntu".to_string(),
                    "xubuntu".to_string(),
                    "lubuntu".to_string(),
                    "pop".to_string(),
                    "mint".to_string(),
                ],
                lines: vec![
                    "if [ -f (loop)/casper/vmlinuz ]; then".to_string(),
                    "  linux (loop)/casper/vmlinuz boot=casper iso-scan/filename={{isofile}} noeject noprompt --"
                        .to_string(),
                    "  initrd (loop)/casper/initrd".to_string(),
                    "else".to_string(),
                    "  echo \"Ubuntu-like profile did not match ISO layout\"".to_string(),
                    "fi".to_string(),
                ],
            },
            IsoProfileConfig {
                name: "debian-like".to_string(),
                filename_contains: vec!["debian".to_string(), "kali".to_string()],
                lines: vec![
                    "if [ -f (loop)/live/vmlinuz ]; then".to_string(),
                    "  linux (loop)/live/vmlinuz boot=live findiso={{isofile}} components --"
                        .to_string(),
                    "  initrd (loop)/live/initrd.img".to_string(),
                    "elif [ -f (loop)/casper/vmlinuz ]; then".to_string(),
                    "  linux (loop)/casper/vmlinuz boot=casper iso-scan/filename={{isofile}} noeject noprompt --"
                        .to_string(),
                    "  initrd (loop)/casper/initrd".to_string(),
                    "else".to_string(),
                    "  echo \"Debian-like profile did not match ISO layout\"".to_string(),
                    "fi".to_string(),
                ],
            },
            IsoProfileConfig {
                name: "arch-like".to_string(),
                filename_contains: vec![
                    "arch".to_string(),
                    "manjaro".to_string(),
                    "endeavouros".to_string(),
                ],
                lines: vec![
                    "if [ -f (loop)/arch/boot/x86_64/vmlinuz-linux ]; then".to_string(),
                    "  linux (loop)/arch/boot/x86_64/vmlinuz-linux img_loop={{isofile}} archisobasedir=arch --"
                        .to_string(),
                    "  initrd (loop)/arch/boot/x86_64/initramfs-linux.img".to_string(),
                    "else".to_string(),
                    "  echo \"Arch-like profile did not match ISO layout\"".to_string(),
                    "fi".to_string(),
                ],
            },
        ],
        iso_fallback_lines: vec![
            "echo \"Generic ISO profile: no kernel template matched yet\"".to_string(),
        ],
        img_lines: vec![
            "loopback loop {{imgfile}}".to_string(),
            "chainloader (loop)+1".to_string(),
        ],
        wim_lines: vec!["echo \"WIM boot not yet implemented: {{wimfile}}\"".to_string()],
    }
}

pub fn load_boot_menu_config(path: &Path) -> Result<BootMenuConfig, BootMenuConfigError> {
    let bytes = fs::read(path).map_err(|source| BootMenuConfigError::ReadConfig {
        path: path.to_path_buf(),
        source,
    })?;

    let config: BootMenuConfig =
        serde_json::from_slice(&bytes).map_err(|source| BootMenuConfigError::ParseConfig {
            path: path.to_path_buf(),
            source,
        })?;

    validate_boot_menu_config(&config)?;
    Ok(config)
}

pub fn validate_boot_menu_config(config: &BootMenuConfig) -> Result<(), BootMenuConfigError> {
    if config.iso_fallback_lines.is_empty() {
        return Err(BootMenuConfigError::InvalidConfig {
            message: "iso_fallback_lines must not be empty".to_string(),
        });
    }

    let mut seen = HashSet::new();
    for profile in &config.iso_profiles {
        if profile.name.trim().is_empty() {
            return Err(BootMenuConfigError::InvalidConfig {
                message: "iso profile name must not be empty".to_string(),
            });
        }
        if !seen.insert(profile.name.clone()) {
            return Err(BootMenuConfigError::InvalidConfig {
                message: format!("duplicate iso profile name: {}", profile.name),
            });
        }
        if profile.lines.is_empty() {
            return Err(BootMenuConfigError::InvalidConfig {
                message: format!("iso profile '{}' has no lines", profile.name),
            });
        }
    }

    Ok(())
}

pub fn build_grub_menu(media_root: &Path, candidates: &[MediaCandidate]) -> String {
    let config = default_boot_menu_config();
    build_grub_menu_with_config(media_root, candidates, &config)
}

pub fn build_grub_menu_with_config(
    media_root: &Path,
    candidates: &[MediaCandidate],
    config: &BootMenuConfig,
) -> String {
    let mut out = String::new();
    out.push_str(&format!("set timeout={}\n", config.timeout_seconds));
    out.push_str(&format!("set default={}\n\n", config.default_entry));

    for candidate in candidates {
        let entry = to_entry(media_root, candidate, config);
        push_entry(&mut out, &entry, config);
    }

    out
}

pub fn generate_grub_menu_for_root(media_root: &Path) -> std::io::Result<String> {
    let candidates = scan_media(media_root)?;
    Ok(build_grub_menu(media_root, &candidates))
}

pub fn generate_grub_menu_for_root_with_config(
    media_root: &Path,
    config: &BootMenuConfig,
) -> std::io::Result<String> {
    let candidates = scan_media(media_root)?;
    Ok(build_grub_menu_with_config(media_root, &candidates, config))
}

pub fn write_grub_menu(output_path: &Path, menu: &str) -> std::io::Result<()> {
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(output_path, menu)
}

fn to_entry(
    media_root: &Path,
    candidate: &MediaCandidate,
    config: &BootMenuConfig,
) -> BootMenuEntry {
    let rel = candidate
        .path
        .strip_prefix(media_root)
        .unwrap_or(candidate.path.as_path());
    let media_path = to_grub_path(rel);
    let title = candidate
        .path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("media")
        .to_string();

    let iso_profile_name = if candidate.kind == MediaKind::Iso {
        select_iso_profile_name(&title, config)
    } else {
        None
    };

    BootMenuEntry {
        title,
        media_path,
        kind: candidate.kind,
        iso_profile_name,
    }
}

pub fn select_iso_profile_name(file_name: &str, config: &BootMenuConfig) -> Option<String> {
    let lower = file_name.to_ascii_lowercase();

    for profile in &config.iso_profiles {
        if profile
            .filename_contains
            .iter()
            .any(|needle| lower.contains(&needle.to_ascii_lowercase()))
        {
            return Some(profile.name.clone());
        }
    }

    None
}

fn to_grub_path(path: &Path) -> String {
    let rel = normalize_relative(path);
    if rel.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", rel)
    }
}

fn normalize_relative(path: &Path) -> String {
    let raw = path
        .iter()
        .map(|c| c.to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    raw.replace('\\', "/")
}

fn push_entry(out: &mut String, entry: &BootMenuEntry, config: &BootMenuConfig) {
    match entry.kind {
        MediaKind::Iso => {
            out.push_str(&format!("menuentry \"{}\" {{\n", entry.title));
            out.push_str(&format!("  set isofile=\"{}\"\n", entry.media_path));
            out.push_str("  loopback loop $isofile\n");

            if let Some(profile_name) = &entry.iso_profile_name {
                if let Some(profile) = config.iso_profiles.iter().find(|p| &p.name == profile_name)
                {
                    out.push_str(&format!("  # profile: {}\n", profile.name));
                    for line in &profile.lines {
                        out.push_str("  ");
                        out.push_str(&render_template(line));
                        out.push('\n');
                    }
                }
            } else {
                for line in &config.iso_fallback_lines {
                    out.push_str("  ");
                    out.push_str(&render_template(line));
                    out.push('\n');
                }
            }

            out.push_str("}\n\n");
        }
        MediaKind::Img => {
            out.push_str(&format!("menuentry \"{}\" {{\n", entry.title));
            out.push_str(&format!("  set imgfile=\"{}\"\n", entry.media_path));
            for line in &config.img_lines {
                out.push_str("  ");
                out.push_str(&render_template(line));
                out.push('\n');
            }
            out.push_str("}\n\n");
        }
        MediaKind::Wim => {
            out.push_str(&format!("menuentry \"{}\" {{\n", entry.title));
            out.push_str(&format!("  set wimfile=\"{}\"\n", entry.media_path));
            for line in &config.wim_lines {
                out.push_str("  ");
                out.push_str(&render_template(line));
                out.push('\n');
            }
            out.push_str("}\n\n");
        }
        MediaKind::Unknown => {}
    }
}

fn render_template(line: &str) -> String {
    line.replace("{{isofile}}", "$isofile")
        .replace("{{imgfile}}", "$imgfile")
        .replace("{{wimfile}}", "$wimfile")
}

#[cfg(test)]
mod tests {
    use super::{
        build_grub_menu, build_grub_menu_with_config, default_boot_menu_config,
        generate_grub_menu_for_root, load_boot_menu_config, select_iso_profile_name,
        validate_boot_menu_config, write_grub_menu, BootMenuConfig, BootMenuConfigError,
        IsoProfileConfig,
    };
    use crate::scan::{MediaCandidate, MediaKind};
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_root(prefix: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time before epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("{prefix}_{unique}"))
    }

    #[test]
    fn render_menu_entries_for_iso_and_img() {
        let root = PathBuf::from("/media");
        let candidates = vec![
            MediaCandidate {
                path: root.join("ubuntu.iso"),
                kind: MediaKind::Iso,
                size_bytes: 1,
            },
            MediaCandidate {
                path: root.join("tools/alpine.img"),
                kind: MediaKind::Img,
                size_bytes: 2,
            },
        ];

        let menu = build_grub_menu(&root, &candidates);
        assert!(menu.contains("menuentry \"ubuntu.iso\""));
        assert!(menu.contains("set isofile=\"/ubuntu.iso\""));
        assert!(menu.contains("boot=casper"));
        assert!(menu.contains("menuentry \"alpine.img\""));
        assert!(menu.contains("set imgfile=\"/tools/alpine.img\""));
    }

    #[test]
    fn profile_selection_comes_from_config() {
        let mut config = default_boot_menu_config();
        config.iso_profiles = vec![IsoProfileConfig {
            name: "my-custom".to_string(),
            filename_contains: vec!["rescue".to_string()],
            lines: vec!["echo CUSTOM".to_string()],
        }];

        let root = PathBuf::from("/media");
        let candidates = vec![MediaCandidate {
            path: root.join("rescue.iso"),
            kind: MediaKind::Iso,
            size_bytes: 1,
        }];

        let menu = build_grub_menu_with_config(&root, &candidates, &config);
        assert!(menu.contains("# profile: my-custom"));
        assert!(menu.contains("echo CUSTOM"));
    }

    #[test]
    fn select_iso_profile_name_matches_by_filename_contains() {
        let config = default_boot_menu_config();
        let selected = select_iso_profile_name("archlinux-2026.iso", &config);
        assert_eq!(selected.as_deref(), Some("arch-like"));
    }

    #[test]
    fn load_config_json_and_validate() {
        let root = unique_root("rv_boot_menu_cfg");
        fs::create_dir_all(&root).expect("create temp dir");
        let path = root.join("boot-menu.json");

        let body = r#"{
  "timeout_seconds": 5,
  "default_entry": 1,
  "iso_profiles": [
    {
      "name": "custom",
      "filename_contains": ["custom"],
      "lines": ["echo custom"]
    }
  ],
  "iso_fallback_lines": ["echo fallback"],
  "img_lines": ["chainloader (loop)+1"],
  "wim_lines": ["echo wim"]
}"#;

        fs::write(&path, body).expect("write config json");
        let config = load_boot_menu_config(&path).expect("load config");

        assert_eq!(config.timeout_seconds, 5);
        assert_eq!(config.default_entry, 1);
        assert_eq!(config.iso_profiles.len(), 1);

        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn invalid_config_rejects_duplicate_profile_names() {
        let config = BootMenuConfig {
            timeout_seconds: 10,
            default_entry: 0,
            iso_profiles: vec![
                IsoProfileConfig {
                    name: "dup".to_string(),
                    filename_contains: vec!["a".to_string()],
                    lines: vec!["echo a".to_string()],
                },
                IsoProfileConfig {
                    name: "dup".to_string(),
                    filename_contains: vec!["b".to_string()],
                    lines: vec!["echo b".to_string()],
                },
            ],
            iso_fallback_lines: vec!["echo fallback".to_string()],
            img_lines: vec!["chainloader (loop)+1".to_string()],
            wim_lines: vec!["echo wim".to_string()],
        };

        let error = validate_boot_menu_config(&config).expect_err("config should be invalid");
        assert!(matches!(error, BootMenuConfigError::InvalidConfig { .. }));
    }

    #[test]
    fn generate_menu_scans_and_filters_media() {
        let root = unique_root("rv_boot_menu_scan");
        fs::create_dir_all(root.join("nested")).expect("create dirs");
        fs::write(root.join("a.iso"), b"x").expect("write iso");
        fs::write(root.join("nested/b.img"), b"x").expect("write img");
        fs::write(root.join("skip.txt"), b"x").expect("write txt");

        let menu = generate_grub_menu_for_root(&root).expect("generate menu");
        assert!(menu.contains("menuentry \"a.iso\""));
        assert!(menu.contains("menuentry \"b.img\""));
        assert!(!menu.contains("skip.txt"));

        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn write_menu_creates_parent_directory() {
        let root = unique_root("rv_boot_menu_write");
        let out = root.join("boot/grub/grub.cfg");
        write_grub_menu(&out, "set timeout=1\n").expect("write menu");

        let body = fs::read_to_string(&out).expect("read menu");
        assert_eq!(body, "set timeout=1\n");

        fs::remove_dir_all(root).expect("cleanup");
    }
}
