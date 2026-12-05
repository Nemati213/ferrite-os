#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsError {
    Disk,
    NotFormatted,
    Corrupted,
    NameTooLong,
    InvalidName,
    NoSpace,
}
