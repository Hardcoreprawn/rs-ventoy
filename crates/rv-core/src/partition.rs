use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

const SECTOR_SIZE: u64 = 512;
const MIN_PARTITION_TABLE_BYTES: usize = 1024;
const MAX_PARTITION_READ_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PartitionTableKind {
    Mbr,
    Gpt,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Partition {
    pub index: u32,
    pub start_lba: u64,
    pub end_lba: u64,
    pub size_bytes: u64,
    pub partition_type: String,
    pub bootable: bool,
    pub flags: Vec<String>,
    pub name: Option<String>,
    pub table_kind: PartitionTableKind,
}

#[derive(Debug, thiserror::Error)]
pub enum PartitionError {
    #[error("failed to open device for partition discovery: {path}")]
    OpenDevice {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to read device for partition discovery: {path}")]
    ReadDevice {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("partition table data too small: expected at least {expected} bytes, got {actual}")]
    DataTooSmall { expected: usize, actual: usize },
    #[error("invalid mbr signature")]
    InvalidMbrSignature,
    #[error("invalid gpt header signature")]
    InvalidGptHeader,
    #[error("invalid gpt entry layout")]
    InvalidGptEntryLayout,
    #[error("unsupported or empty partition table")]
    UnsupportedPartitionTable,
}

pub fn list_partitions(device: &Path) -> Result<Vec<Partition>, PartitionError> {
    let mut file = File::open(device).map_err(|source| PartitionError::OpenDevice {
        path: device.to_path_buf(),
        source,
    })?;

    let mut buffer = vec![0_u8; MAX_PARTITION_READ_BYTES];
    let mut total_read = 0_usize;

    while total_read < MAX_PARTITION_READ_BYTES {
        let read_now =
            file.read(&mut buffer[total_read..])
                .map_err(|source| PartitionError::ReadDevice {
                    path: device.to_path_buf(),
                    source,
                })?;
        if read_now == 0 {
            break;
        }
        total_read += read_now;
    }

    buffer.truncate(total_read);
    parse_partitions(&buffer)
}

pub fn parse_partitions(bytes: &[u8]) -> Result<Vec<Partition>, PartitionError> {
    if bytes.len() < MIN_PARTITION_TABLE_BYTES {
        return Err(PartitionError::DataTooSmall {
            expected: MIN_PARTITION_TABLE_BYTES,
            actual: bytes.len(),
        });
    }

    let mbr_entries = parse_mbr_entries(bytes)?;
    let has_protective_mbr = mbr_entries
        .iter()
        .any(|entry| entry.partition_type.eq_ignore_ascii_case("mbr:0xee"));

    if has_protective_mbr && has_gpt_header(bytes) {
        let gpt_entries = parse_gpt_entries(bytes)?;
        if !gpt_entries.is_empty() {
            return Ok(gpt_entries);
        }
    }

    if !mbr_entries.is_empty() {
        return Ok(mbr_entries);
    }

    if has_gpt_header(bytes) {
        let gpt_entries = parse_gpt_entries(bytes)?;
        if !gpt_entries.is_empty() {
            return Ok(gpt_entries);
        }
    }

    Err(PartitionError::UnsupportedPartitionTable)
}

fn parse_mbr_entries(bytes: &[u8]) -> Result<Vec<Partition>, PartitionError> {
    let mbr_sector = bytes
        .get(0..SECTOR_SIZE as usize)
        .ok_or(PartitionError::DataTooSmall {
            expected: SECTOR_SIZE as usize,
            actual: bytes.len(),
        })?;

    if mbr_sector[510] != 0x55 || mbr_sector[511] != 0xAA {
        return Err(PartitionError::InvalidMbrSignature);
    }

    let mut partitions = Vec::new();
    for slot in 0..4_usize {
        let offset = 446 + slot * 16;
        let entry = &mbr_sector[offset..offset + 16];

        let partition_type = entry[4];
        if partition_type == 0 {
            continue;
        }

        let status = entry[0];
        let start_lba = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as u64;
        let sector_count = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as u64;
        let end_lba = if sector_count == 0 {
            start_lba
        } else {
            start_lba.saturating_add(sector_count).saturating_sub(1)
        };

        let mut flags = Vec::new();
        if status == 0x80 {
            flags.push("bootable".to_string());
        }

        partitions.push(Partition {
            index: (slot + 1) as u32,
            start_lba,
            end_lba,
            size_bytes: sector_count.saturating_mul(SECTOR_SIZE),
            partition_type: format!("mbr:0x{partition_type:02x}"),
            bootable: status == 0x80,
            flags,
            name: None,
            table_kind: PartitionTableKind::Mbr,
        });
    }

    Ok(partitions)
}

fn has_gpt_header(bytes: &[u8]) -> bool {
    let header_offset = SECTOR_SIZE as usize;
    bytes
        .get(header_offset..header_offset + 8)
        .map(|signature| signature == b"EFI PART")
        .unwrap_or(false)
}

fn parse_gpt_entries(bytes: &[u8]) -> Result<Vec<Partition>, PartitionError> {
    let header_offset = SECTOR_SIZE as usize;
    let header = bytes
        .get(header_offset..header_offset + SECTOR_SIZE as usize)
        .ok_or(PartitionError::DataTooSmall {
            expected: MIN_PARTITION_TABLE_BYTES,
            actual: bytes.len(),
        })?;

    if &header[0..8] != b"EFI PART" {
        return Err(PartitionError::InvalidGptHeader);
    }

    let partition_entry_lba = u64::from_le_bytes([
        header[72], header[73], header[74], header[75], header[76], header[77], header[78],
        header[79],
    ]);
    let partition_entry_count =
        u32::from_le_bytes([header[80], header[81], header[82], header[83]]);
    let partition_entry_size = u32::from_le_bytes([header[84], header[85], header[86], header[87]]);

    if partition_entry_size < 128 {
        return Err(PartitionError::InvalidGptEntryLayout);
    }

    let table_offset = partition_entry_lba
        .checked_mul(SECTOR_SIZE)
        .and_then(|v| usize::try_from(v).ok())
        .ok_or(PartitionError::InvalidGptEntryLayout)?;
    let entry_size =
        usize::try_from(partition_entry_size).map_err(|_| PartitionError::InvalidGptEntryLayout)?;

    let mut partitions = Vec::new();
    let max_entries = partition_entry_count.min(256);

    for slot in 0..max_entries {
        let slot_offset = table_offset
            .checked_add(slot as usize * entry_size)
            .ok_or(PartitionError::InvalidGptEntryLayout)?;
        let entry = bytes
            .get(slot_offset..slot_offset + entry_size)
            .ok_or(PartitionError::InvalidGptEntryLayout)?;

        let type_guid_raw = &entry[0..16];
        if type_guid_raw.iter().all(|byte| *byte == 0) {
            continue;
        }

        let first_lba = u64::from_le_bytes([
            entry[32], entry[33], entry[34], entry[35], entry[36], entry[37], entry[38], entry[39],
        ]);
        let last_lba = u64::from_le_bytes([
            entry[40], entry[41], entry[42], entry[43], entry[44], entry[45], entry[46], entry[47],
        ]);
        let attrs = u64::from_le_bytes([
            entry[48], entry[49], entry[50], entry[51], entry[52], entry[53], entry[54], entry[55],
        ]);

        let sectors = if last_lba >= first_lba {
            last_lba - first_lba + 1
        } else {
            0
        };

        let mut flags = Vec::new();
        if attrs != 0 {
            flags.push(format!("attrs=0x{attrs:016x}"));
        }

        partitions.push(Partition {
            index: slot + 1,
            start_lba: first_lba,
            end_lba: last_lba,
            size_bytes: sectors.saturating_mul(SECTOR_SIZE),
            partition_type: format!("gpt:{}", format_guid(type_guid_raw)),
            bootable: false,
            flags,
            name: parse_gpt_name(&entry[56..128]),
            table_kind: PartitionTableKind::Gpt,
        });
    }

    Ok(partitions)
}

fn format_guid(raw: &[u8]) -> String {
    let d1 = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
    let d2 = u16::from_le_bytes([raw[4], raw[5]]);
    let d3 = u16::from_le_bytes([raw[6], raw[7]]);
    format!(
        "{d1:08x}-{d2:04x}-{d3:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        raw[8], raw[9], raw[10], raw[11], raw[12], raw[13], raw[14], raw[15]
    )
}

fn parse_gpt_name(name_bytes: &[u8]) -> Option<String> {
    let mut utf16 = Vec::new();
    for chunk in name_bytes.chunks_exact(2) {
        let value = u16::from_le_bytes([chunk[0], chunk[1]]);
        if value == 0 {
            break;
        }
        utf16.push(value);
    }

    if utf16.is_empty() {
        return None;
    }

    String::from_utf16(&utf16).ok()
}

#[cfg(test)]
mod tests {
    use super::{list_partitions, parse_partitions, PartitionError, PartitionTableKind};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_root(prefix: &str) -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time before epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("{prefix}_{unique}"))
    }

    fn build_mbr_image() -> Vec<u8> {
        let mut bytes = vec![0_u8; 1024];
        bytes[510] = 0x55;
        bytes[511] = 0xAA;
        bytes[446] = 0x80;
        bytes[446 + 4] = 0x07;
        bytes[446 + 8..446 + 12].copy_from_slice(&2048_u32.to_le_bytes());
        bytes[446 + 12..446 + 16].copy_from_slice(&4096_u32.to_le_bytes());
        bytes
    }

    fn build_gpt_image() -> Vec<u8> {
        let mut bytes = vec![0_u8; 4096];

        bytes[510] = 0x55;
        bytes[511] = 0xAA;
        bytes[446 + 4] = 0xEE;
        bytes[446 + 8..446 + 12].copy_from_slice(&1_u32.to_le_bytes());
        bytes[446 + 12..446 + 16].copy_from_slice(&0xFF_FF_FF_u32.to_le_bytes());

        let header_offset = 512;
        bytes[header_offset..header_offset + 8].copy_from_slice(b"EFI PART");
        bytes[header_offset + 8..header_offset + 12]
            .copy_from_slice(&0x0001_0000_u32.to_le_bytes());
        bytes[header_offset + 12..header_offset + 16].copy_from_slice(&92_u32.to_le_bytes());
        bytes[header_offset + 72..header_offset + 80].copy_from_slice(&2_u64.to_le_bytes());
        bytes[header_offset + 80..header_offset + 84].copy_from_slice(&4_u32.to_le_bytes());
        bytes[header_offset + 84..header_offset + 88].copy_from_slice(&128_u32.to_le_bytes());

        let entry_offset = 1024;
        let type_guid: [u8; 16] = [
            0xa2, 0xa0, 0xd0, 0xeb, 0xe5, 0xb9, 0x33, 0x44, 0x87, 0xc0, 0x68, 0xb6, 0xb7, 0x26,
            0x99, 0xc7,
        ];
        bytes[entry_offset..entry_offset + 16].copy_from_slice(&type_guid);
        bytes[entry_offset + 16..entry_offset + 32].copy_from_slice(&[1_u8; 16]);
        bytes[entry_offset + 32..entry_offset + 40].copy_from_slice(&2048_u64.to_le_bytes());
        bytes[entry_offset + 40..entry_offset + 48].copy_from_slice(&4095_u64.to_le_bytes());

        let name = "RV-DATA";
        let mut name_utf16_bytes = Vec::new();
        for unit in name.encode_utf16() {
            name_utf16_bytes.extend_from_slice(&unit.to_le_bytes());
        }
        bytes[entry_offset + 56..entry_offset + 56 + name_utf16_bytes.len()]
            .copy_from_slice(&name_utf16_bytes);

        bytes
    }

    #[test]
    fn parse_mbr_partition_entries() {
        let image = build_mbr_image();
        let partitions = parse_partitions(&image).expect("parse mbr image");

        assert_eq!(partitions.len(), 1);
        assert_eq!(partitions[0].table_kind, PartitionTableKind::Mbr);
        assert_eq!(partitions[0].partition_type, "mbr:0x07");
        assert_eq!(partitions[0].start_lba, 2048);
        assert_eq!(partitions[0].size_bytes, 4096 * 512);
        assert!(partitions[0].bootable);
    }

    #[test]
    fn parse_gpt_partition_entries() {
        let image = build_gpt_image();
        let partitions = parse_partitions(&image).expect("parse gpt image");

        assert_eq!(partitions.len(), 1);
        assert_eq!(partitions[0].table_kind, PartitionTableKind::Gpt);
        assert!(partitions[0].partition_type.starts_with("gpt:"));
        assert_eq!(partitions[0].start_lba, 2048);
        assert_eq!(partitions[0].end_lba, 4095);
        assert_eq!(partitions[0].name.as_deref(), Some("RV-DATA"));
    }

    #[test]
    fn parse_prefers_gpt_over_protective_mbr() {
        let image = build_gpt_image();
        let partitions = parse_partitions(&image).expect("parse gpt image");

        assert_eq!(partitions[0].table_kind, PartitionTableKind::Gpt);
        assert_ne!(partitions[0].partition_type, "mbr:0xee");
    }

    #[test]
    fn parse_rejects_invalid_mbr_signature() {
        let image = vec![0_u8; 1024];
        let error = parse_partitions(&image).expect_err("invalid signature should fail");

        assert!(matches!(error, PartitionError::InvalidMbrSignature));
    }

    #[test]
    fn list_partitions_reads_from_disk_image() {
        let root = unique_root("rv_partition_list");
        fs::create_dir_all(&root).expect("create test root");
        let image_path = root.join("mbr.img");
        fs::write(&image_path, build_mbr_image()).expect("write mbr image");

        let partitions = list_partitions(&image_path).expect("list partitions");
        assert_eq!(partitions.len(), 1);
        assert_eq!(partitions[0].table_kind, PartitionTableKind::Mbr);

        fs::remove_dir_all(root).expect("cleanup partition list test root");
    }
}
