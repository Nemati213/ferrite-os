#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsError {
    Disk,
    Corrupted,
    NameTooLong,
    InvalidName,
}
