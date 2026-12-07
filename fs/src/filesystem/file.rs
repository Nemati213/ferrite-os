use alloc::vec::Vec;

use super::FileSystem;
use crate::{BLOCK_SIZE, BlockDevice, DIRECT_BLOCKS, FsError, InodeKind};

impl<D: BlockDevice> FileSystem<D> {
    pub fn read_file(&mut self, number: u32) -> Result<Vec<u8>, FsError> {
        let file = self.read_inode(number)?;
        match file.kind {
            InodeKind::File => {}
            InodeKind::Dir => return Err(FsError::IsADirectory),
            InodeKind::Free => return Err(FsError::NotFound),
        }

        let count = file.block_count as usize;
        let mut data = Vec::new();
        let mut buffer = [0; BLOCK_SIZE];
        for block in &file.direct[..count] {
            self.dev.read_block(*block, &mut buffer)?;
            data.extend_from_slice(&buffer);
        }
        data.truncate(file.size as usize);
        Ok(data)
    }

    pub fn write_file(&mut self, number: u32, data: &[u8]) -> Result<(), FsError> {
        let file = self.read_inode(number)?;
        match file.kind {
            InodeKind::File => {}
            InodeKind::Dir => return Err(FsError::IsADirectory),
            InodeKind::Free => return Err(FsError::NotFound),
        }
        if data.len() > DIRECT_BLOCKS * BLOCK_SIZE {
            return Err(FsError::FileTooLarge);
        }

        let old_count = file.block_count as usize;
        let needed = data.len().div_ceil(BLOCK_SIZE);
        let mut inode = file;

        for i in old_count..needed {
            match self.allocate_block() {
                Ok(block) => inode.direct[i] = block,
                Err(error) => {
                    for block in &inode.direct[old_count..i] {
                        self.free_block(*block)?;
                    }
                    return Err(error);
                }
            }
        }

        for (i, chunk) in data.chunks(BLOCK_SIZE).enumerate() {
            let mut buffer = [0; BLOCK_SIZE];
            buffer[..chunk.len()].copy_from_slice(chunk);
            self.dev.write_block(inode.direct[i], &buffer)?;
        }

        for pointer in &mut inode.direct[needed..] {
            *pointer = 0;
        }
        inode.size = data.len() as u32;
        inode.block_count = needed as u32;
        self.write_inode(number, &inode)?;

        if needed < old_count {
            for block in &file.direct[needed..old_count] {
                self.free_block(*block)?;
            }
        }
        Ok(())
    }

    pub fn append_file(&mut self, number: u32, data: &[u8]) -> Result<(), FsError> {
        let mut content = self.read_file(number)?;
        content.extend_from_slice(data);
        self.write_file(number, &content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filesystem::testing::*;
    use crate::{Inode, ROOT_INODE};

    #[test]
    fn read_file_returns_size_bytes() {
        let mut disk = formatted_disk();
        disk.write_block(6, &[b'a'; BLOCK_SIZE]).unwrap();
        disk.write_block(7, &[b'b'; BLOCK_SIZE]).unwrap();
        let mut fs = FileSystem::mount(disk).unwrap();

        let mut file = Inode::empty();
        file.kind = InodeKind::File;
        file.size = 700;
        file.block_count = 2;
        file.direct[0] = 6;
        file.direct[1] = 7;
        fs.write_inode(1, &file).unwrap();

        let mut expected = vec![b'a'; 512];
        expected.extend_from_slice(&[b'b'; 188]);
        assert_eq!(fs.read_file(1), Ok(expected));
    }

    #[test]
    fn read_empty_file() {
        let mut fs = mounted();
        let number = fs.allocate_inode(InodeKind::File).unwrap();
        assert_eq!(fs.read_file(number), Ok(Vec::new()));
    }

    #[test]
    fn read_file_errors() {
        let mut fs = mounted();
        assert_eq!(fs.read_file(ROOT_INODE), Err(FsError::IsADirectory));
        assert_eq!(fs.read_file(5), Err(FsError::NotFound));
        assert_eq!(fs.read_file(16), Err(FsError::Corrupted));

        let mut file = sample_file();
        file.direct[0] = 2;
        fs.write_inode(1, &file).unwrap();
        assert_eq!(fs.read_file(1), Err(FsError::Corrupted));
    }

    #[test]
    fn written_file_survives_remount() {
        let (mut fs, number) = mounted_with_file();
        fs.write_file(number, b"hello").unwrap();

        let mut fs = FileSystem::mount(fs.unmount()).unwrap();
        assert_eq!(fs.read_file(number), Ok(b"hello".to_vec()));
        let inode = fs.read_inode(number).unwrap();
        assert_eq!(inode.size, 5);
        assert_eq!(inode.block_count, 1);
        assert_eq!(inode.direct[0], 6);
    }

    #[test]
    fn growing_file_keeps_old_blocks() {
        let (mut fs, number) = mounted_with_file();
        fs.write_file(number, &[1; 100]).unwrap();
        fs.write_file(number, &[2; 1000]).unwrap();

        assert_eq!(fs.read_file(number), Ok(vec![2; 1000]));
        let inode = fs.read_inode(number).unwrap();
        assert_eq!(inode.block_count, 2);
        assert_eq!(&inode.direct[..3], &[6, 7, 0]);
    }

    #[test]
    fn shrinking_file_frees_blocks() {
        let (mut fs, number) = mounted_with_file();
        fs.write_file(number, &[1; 1500]).unwrap();
        fs.write_file(number, &[2; 10]).unwrap();

        assert_eq!(fs.read_file(number), Ok(vec![2; 10]));
        let inode = fs.read_inode(number).unwrap();
        assert_eq!(inode.block_count, 1);
        assert_eq!(&inode.direct[..3], &[6, 0, 0]);
        assert_eq!(fs.allocate_block(), Ok(7));
        assert_eq!(fs.allocate_block(), Ok(8));

        fs.write_file(number, b"").unwrap();
        assert_eq!(fs.read_inode(number).unwrap().block_count, 0);
        assert_eq!(fs.allocate_block(), Ok(6));
    }

    #[test]
    fn short_rewrite_clears_old_tail() {
        let (mut fs, number) = mounted_with_file();
        fs.write_file(number, &[0xFF; 512]).unwrap();
        fs.write_file(number, b"abc").unwrap();

        let mut disk = fs.unmount();
        let mut buffer = [0; BLOCK_SIZE];
        disk.read_block(6, &mut buffer).unwrap();
        assert_eq!(&buffer[..4], b"abc\0");
        assert_eq!(buffer[511], 0);
    }

    #[test]
    fn file_size_limit() {
        let (mut fs, number) = mounted_with_file();
        fs.write_file(number, &[7; 6144]).unwrap();
        assert_eq!(fs.read_inode(number).unwrap().block_count, 12);

        assert_eq!(
            fs.write_file(number, &[8; 6145]),
            Err(FsError::FileTooLarge)
        );
        assert_eq!(fs.append_file(number, b"x"), Err(FsError::FileTooLarge));
        assert_eq!(fs.read_file(number), Ok(vec![7; 6144]));
    }

    #[test]
    fn append_adds_to_end() {
        let (mut fs, number) = mounted_with_file();
        fs.append_file(number, b"hello").unwrap();
        fs.append_file(number, b", world").unwrap();
        assert_eq!(fs.read_file(number), Ok(b"hello, world".to_vec()));

        fs.append_file(number, &[b'!'; 600]).unwrap();
        assert_eq!(fs.read_inode(number).unwrap().block_count, 2);
        assert_eq!(fs.read_file(number).unwrap().len(), 612);
    }

    #[test]
    fn no_space_rolls_back() {
        let (mut fs, number) = mounted_with_file();
        fs.write_file(number, b"old").unwrap();
        while fs.allocate_block().is_ok() {}
        fs.free_block(100).unwrap();
        fs.free_block(200).unwrap();

        assert_eq!(fs.write_file(number, &[1; 2000]), Err(FsError::NoSpace));
        assert_eq!(fs.read_file(number), Ok(b"old".to_vec()));
        assert_eq!(fs.allocate_block(), Ok(100));
        assert_eq!(fs.allocate_block(), Ok(200));
        assert_eq!(fs.allocate_block(), Err(FsError::NoSpace));
    }

    #[test]
    fn write_file_errors() {
        let mut fs = mounted();
        assert_eq!(fs.write_file(ROOT_INODE, b"x"), Err(FsError::IsADirectory));
        assert_eq!(fs.write_file(5, b"x"), Err(FsError::NotFound));
        assert_eq!(fs.append_file(5, b"x"), Err(FsError::NotFound));
        assert_eq!(fs.write_file(16, b"x"), Err(FsError::Corrupted));
    }
}
