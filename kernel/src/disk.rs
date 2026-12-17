use crate::ata;
use fs::{BLOCK_SIZE, BlockDevice, FileSystem, FsError};

pub struct AtaDisk {
    block_count: u32,
}

impl AtaDisk {
    pub fn open() -> Option<AtaDisk> {
        let info = ata::info()?;
        Some(AtaDisk {
            block_count: info.sectors,
        })
    }
}

impl BlockDevice for AtaDisk {
    fn block_count(&self) -> u32 {
        self.block_count
    }

    fn read_block(&mut self, index: u32, buffer: &mut [u8; BLOCK_SIZE]) -> Result<(), FsError> {
        match ata::read_sector(index, buffer) {
            Ok(()) => Ok(()),
            Err(error) => {
                serial_println!("disk: reading block {} failed: {}", index, error);
                Err(FsError::Disk)
            }
        }
    }

    fn write_block(&mut self, index: u32, buffer: &[u8; BLOCK_SIZE]) -> Result<(), FsError> {
        match ata::write_sector(index, buffer) {
            Ok(()) => Ok(()),
            Err(error) => {
                serial_println!("disk: writing block {} failed: {}", index, error);
                Err(FsError::Disk)
            }
        }
    }
}

pub fn format_and_mount(mut disk: AtaDisk) -> Result<FileSystem<AtaDisk>, FsError> {
    fs::format(&mut disk)?;
    FileSystem::mount(disk)
}

pub fn mount() -> Option<FileSystem<AtaDisk>> {
    let disk = match AtaDisk::open() {
        Some(disk) => disk,
        None => {
            print_error!("[fail] fs: no disk, file commands are disabled");
            return None;
        }
    };
    match FileSystem::mount(disk) {
        Ok(file_system) => {
            print_ok!("fs: mounted");
            return Some(file_system);
        }
        Err(FsError::NotFormatted) => {}
        Err(error) => {
            print_error!("[fail] fs: {}, run format to erase the disk", error);
            return None;
        }
    }

    let disk = AtaDisk::open()?;
    match format_and_mount(disk) {
        Ok(file_system) => {
            print_ok!("fs: empty disk, formatted");
            Some(file_system)
        }
        Err(error) => {
            print_error!("[fail] fs: formatting failed: {}", error);
            None
        }
    }
}
