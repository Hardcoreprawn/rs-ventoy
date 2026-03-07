#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParityStatus {
    Todo,
    InProgress,
    Done,
}

#[derive(Debug, Clone)]
pub struct ParityItem {
    pub capability: &'static str,
    pub status: ParityStatus,
}

pub fn baseline_parity_items() -> Vec<ParityItem> {
    vec![
        ParityItem {
            capability: "UEFI boot path",
            status: ParityStatus::Todo,
        },
        ParityItem {
            capability: "BIOS boot path",
            status: ParityStatus::Todo,
        },
        ParityItem {
            capability: "ISO scan and listing",
            status: ParityStatus::Todo,
        },
        ParityItem {
            capability: "Persistent config handling",
            status: ParityStatus::Todo,
        },
    ]
}
