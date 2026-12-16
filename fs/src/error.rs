use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsError {
    Disk,
    NotFormatted,
    Corrupted,
    NotFound,
    AlreadyExists,
    NotADirectory,
    IsADirectory,
    DirectoryNotEmpty,
    NameTooLong,
    InvalidName,
    InvalidMove,
    NoSpace,
    FileTooLarge,
}

impl fmt::Display for FsError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let message = match self {
            FsError::Disk => "disk I/O error",
            FsError::NotFormatted => "disk is not formatted",
            FsError::Corrupted => "file system is corrupted",
            FsError::NotFound => "no such file or directory",
            FsError::AlreadyExists => "already exists",
            FsError::NotADirectory => "not a directory",
            FsError::IsADirectory => "is a directory",
            FsError::DirectoryNotEmpty => "directory not empty",
            FsError::NameTooLong => "name too long",
            FsError::InvalidName => "invalid name",
            FsError::InvalidMove => "cannot move a directory into itself",
            FsError::NoSpace => "no space left on disk",
            FsError::FileTooLarge => "file too large",
        };
        f.write_str(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [FsError; 13] = [
        FsError::Disk,
        FsError::NotFormatted,
        FsError::Corrupted,
        FsError::NotFound,
        FsError::AlreadyExists,
        FsError::NotADirectory,
        FsError::IsADirectory,
        FsError::DirectoryNotEmpty,
        FsError::NameTooLong,
        FsError::InvalidName,
        FsError::InvalidMove,
        FsError::NoSpace,
        FsError::FileTooLarge,
    ];

    #[test]
    fn messages() {
        assert_eq!(FsError::NotFound.to_string(), "no such file or directory");
        assert_eq!(
            format!("rm: {}", FsError::DirectoryNotEmpty),
            "rm: directory not empty"
        );
    }

    #[test]
    fn every_message_is_unique() {
        for (i, first) in ALL.iter().enumerate() {
            assert!(!first.to_string().is_empty());
            for second in &ALL[i + 1..] {
                assert_ne!(first.to_string(), second.to_string());
            }
        }
    }
}
