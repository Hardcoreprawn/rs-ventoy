use rv_core::{list_partitions, parse_partitions, PartitionTableKind};

fn fixture_mbr_image() -> Vec<u8> {
    let mut bytes = vec![0_u8; 1024];
    bytes[510] = 0x55;
    bytes[511] = 0xAA;
    bytes[446] = 0x80;
    bytes[446 + 4] = 0x0c;
    bytes[446 + 8..446 + 12].copy_from_slice(&2048_u32.to_le_bytes());
    bytes[446 + 12..446 + 16].copy_from_slice(&8192_u32.to_le_bytes());
    bytes
}

fn fixture_gpt_image() -> Vec<u8> {
    let mut bytes = vec![0_u8; 4096];

    bytes[510] = 0x55;
    bytes[511] = 0xAA;
    bytes[446 + 4] = 0xEE;
    bytes[446 + 8..446 + 12].copy_from_slice(&1_u32.to_le_bytes());
    bytes[446 + 12..446 + 16].copy_from_slice(&0xFF_FF_FF_u32.to_le_bytes());

    let header_offset = 512;
    bytes[header_offset..header_offset + 8].copy_from_slice(b"EFI PART");
    bytes[header_offset + 8..header_offset + 12].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
    bytes[header_offset + 12..header_offset + 16].copy_from_slice(&92_u32.to_le_bytes());
    bytes[header_offset + 72..header_offset + 80].copy_from_slice(&2_u64.to_le_bytes());
    bytes[header_offset + 80..header_offset + 84].copy_from_slice(&8_u32.to_le_bytes());
    bytes[header_offset + 84..header_offset + 88].copy_from_slice(&128_u32.to_le_bytes());

    let entry_offset = 1024;
    let type_guid: [u8; 16] = [
        0xaf, 0x3d, 0xc6, 0x0f, 0x83, 0x84, 0x72, 0x47, 0x8e, 0x79, 0x3d, 0x69, 0xd8, 0x47, 0x7d,
        0xe4,
    ];
    bytes[entry_offset..entry_offset + 16].copy_from_slice(&type_guid);
    bytes[entry_offset + 16..entry_offset + 32].copy_from_slice(&[2_u8; 16]);
    bytes[entry_offset + 32..entry_offset + 40].copy_from_slice(&4096_u64.to_le_bytes());
    bytes[entry_offset + 40..entry_offset + 48].copy_from_slice(&8191_u64.to_le_bytes());

    let name = "RV-BOOT";
    let mut name_utf16_bytes = Vec::new();
    for unit in name.encode_utf16() {
        name_utf16_bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes[entry_offset + 56..entry_offset + 56 + name_utf16_bytes.len()]
        .copy_from_slice(&name_utf16_bytes);

    bytes
}

#[test]
fn fixture_mbr_layout_is_parsed() {
    let partitions = parse_partitions(&fixture_mbr_image()).expect("parse mbr fixture");
    assert_eq!(partitions.len(), 1);
    assert_eq!(partitions[0].table_kind, PartitionTableKind::Mbr);
    assert_eq!(partitions[0].partition_type, "mbr:0x0c");
    assert_eq!(partitions[0].size_bytes, 8192 * 512);
}

#[test]
fn fixture_gpt_layout_is_parsed() {
    let partitions = parse_partitions(&fixture_gpt_image()).expect("parse gpt fixture");
    assert_eq!(partitions.len(), 1);
    assert_eq!(partitions[0].table_kind, PartitionTableKind::Gpt);
    assert_eq!(partitions[0].name.as_deref(), Some("RV-BOOT"));
    assert!(partitions[0].partition_type.starts_with("gpt:"));
}

#[test]
fn list_partitions_reads_fixture_file() {
    let root = std::env::temp_dir().join(format!(
        "rv_partition_fixture_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time before epoch")
            .as_nanos()
    ));

    std::fs::create_dir_all(&root).expect("create fixture root");
    let image_path = root.join("gpt.img");
    std::fs::write(&image_path, fixture_gpt_image()).expect("write fixture image");

    let partitions = list_partitions(&image_path).expect("list partitions from fixture file");
    assert_eq!(partitions.len(), 1);
    assert_eq!(partitions[0].table_kind, PartitionTableKind::Gpt);

    std::fs::remove_dir_all(root).expect("cleanup fixture root");
}
