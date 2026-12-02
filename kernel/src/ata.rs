use crate::timer;
use alloc::string::String;
use core::fmt;
use spin::Mutex;
use x86_64::instructions::port::Port;

pub const SECTOR_SIZE: usize = 512;
const WORDS_PER_SECTOR: usize = SECTOR_SIZE / 2;

const IO_BASE: u16 = 0x1F0;
const CONTROL_BASE: u16 = 0x3F6;

const SELECT_SLAVE_LBA: u8 = 0xF0;
const CONTROL_NO_INTERRUPTS: u8 = 0x02;

const STATUS_ERR: u8 = 0x01;
const STATUS_DRQ: u8 = 0x08;
const STATUS_DF: u8 = 0x20;
const STATUS_BSY: u8 = 0x80;

const COMMAND_READ_SECTORS: u8 = 0x20;
const COMMAND_WRITE_SECTORS: u8 = 0x30;
const COMMAND_CACHE_FLUSH: u8 = 0xE7;
const COMMAND_IDENTIFY: u8 = 0xEC;

const MAX_LBA28_SECTORS: u32 = 1 << 28;
const TIMEOUT_TICKS: u64 = timer::TICKS_PER_SECOND;

static DRIVE: Mutex<AtaDrive> = Mutex::new(AtaDrive::new());

#[derive(Clone)]
pub struct DiskInfo {
    pub model: String,
    pub sectors: u32,
}

#[derive(Debug)]
pub enum AtaError {
    NoDevice,
    Timeout,
    DeviceError(u8),
    OutOfRange,
}

impl fmt::Display for AtaError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            AtaError::NoDevice => write!(f, "disk not found"),
            AtaError::Timeout => write!(f, "disk does not respond"),
            AtaError::DeviceError(code) => write!(f, "disk error, code {:#04x}", code),
            AtaError::OutOfRange => write!(f, "sector number is out of range"),
        }
    }
}

struct AtaDrive {
    data: Port<u16>,
    error: Port<u8>,
    sector_count: Port<u8>,
    lba_low: Port<u8>,
    lba_mid: Port<u8>,
    lba_high: Port<u8>,
    drive_select: Port<u8>,
    status: Port<u8>,
    command: Port<u8>,
    alt_status: Port<u8>,
    control: Port<u8>,
    info: Option<DiskInfo>,
}

impl AtaDrive {
    const fn new() -> AtaDrive {
        AtaDrive {
            data: Port::new(IO_BASE),
            error: Port::new(IO_BASE + 1),
            sector_count: Port::new(IO_BASE + 2),
            lba_low: Port::new(IO_BASE + 3),
            lba_mid: Port::new(IO_BASE + 4),
            lba_high: Port::new(IO_BASE + 5),
            drive_select: Port::new(IO_BASE + 6),
            status: Port::new(IO_BASE + 7),
            command: Port::new(IO_BASE + 7),
            alt_status: Port::new(CONTROL_BASE),
            control: Port::new(CONTROL_BASE),
            info: None,
        }
    }

    fn identify(&mut self) -> Result<DiskInfo, AtaError> {
        unsafe {
            self.control.write(CONTROL_NO_INTERRUPTS);
            self.drive_select.write(SELECT_SLAVE_LBA);
        }
        self.delay_400ns();
        unsafe {
            self.sector_count.write(0);
            self.lba_low.write(0);
            self.lba_mid.write(0);
            self.lba_high.write(0);
            self.command.write(COMMAND_IDENTIFY);
        }

        let status = unsafe { self.status.read() };
        if status == 0 {
            return Err(AtaError::NoDevice);
        }
        self.wait_not_busy()?;

        let mid = unsafe { self.lba_mid.read() };
        let high = unsafe { self.lba_high.read() };
        if mid != 0 || high != 0 {
            return Err(AtaError::NoDevice);
        }
        self.wait_data_ready()?;

        let mut words = [0u16; WORDS_PER_SECTOR];
        for word in words.iter_mut() {
            *word = unsafe { self.data.read() };
        }

        let mut model = String::new();
        for word in &words[27..47] {
            let bytes = word.to_be_bytes();
            model.push(bytes[0] as char);
            model.push(bytes[1] as char);
        }
        let model = String::from(model.trim());

        let mut sectors = ((words[61] as u32) << 16) | words[60] as u32;
        if sectors > MAX_LBA28_SECTORS {
            sectors = MAX_LBA28_SECTORS;
        }

        Ok(DiskInfo { model, sectors })
    }

    fn read_sector(&mut self, lba: u32, buffer: &mut [u8; SECTOR_SIZE]) -> Result<(), AtaError> {
        self.check_lba(lba)?;
        self.start_command(lba, COMMAND_READ_SECTORS)?;
        self.wait_data_ready()?;
        for i in 0..WORDS_PER_SECTOR {
            let word = unsafe { self.data.read() };
            let bytes = word.to_le_bytes();
            buffer[i * 2] = bytes[0];
            buffer[i * 2 + 1] = bytes[1];
        }
        Ok(())
    }

    fn write_sector(&mut self, lba: u32, buffer: &[u8; SECTOR_SIZE]) -> Result<(), AtaError> {
        self.check_lba(lba)?;
        self.start_command(lba, COMMAND_WRITE_SECTORS)?;
        self.wait_data_ready()?;
        for i in 0..WORDS_PER_SECTOR {
            let word = u16::from_le_bytes([buffer[i * 2], buffer[i * 2 + 1]]);
            unsafe { self.data.write(word) };
        }
        self.wait_done()?;
        unsafe { self.command.write(COMMAND_CACHE_FLUSH) };
        self.wait_done()
    }

    fn check_lba(&self, lba: u32) -> Result<(), AtaError> {
        match &self.info {
            None => Err(AtaError::NoDevice),
            Some(info) => {
                if lba >= info.sectors {
                    Err(AtaError::OutOfRange)
                } else {
                    Ok(())
                }
            }
        }
    }

    fn start_command(&mut self, lba: u32, command: u8) -> Result<(), AtaError> {
        self.wait_not_busy()?;
        let lba_top = ((lba >> 24) & 0x0F) as u8;
        unsafe { self.drive_select.write(SELECT_SLAVE_LBA | lba_top) };
        self.delay_400ns();
        self.wait_not_busy()?;
        unsafe {
            self.sector_count.write(1);
            self.lba_low.write(lba as u8);
            self.lba_mid.write((lba >> 8) as u8);
            self.lba_high.write((lba >> 16) as u8);
            self.command.write(command);
        }
        Ok(())
    }

    fn delay_400ns(&mut self) {
        for _ in 0..4 {
            unsafe { self.alt_status.read() };
        }
    }

    fn wait_not_busy(&mut self) -> Result<u8, AtaError> {
        let deadline = timer::ticks() + TIMEOUT_TICKS;
        loop {
            let status = unsafe { self.status.read() };
            if status & STATUS_BSY == 0 {
                return Ok(status);
            }
            if timer::ticks() >= deadline {
                return Err(AtaError::Timeout);
            }
            core::hint::spin_loop();
        }
    }

    fn wait_data_ready(&mut self) -> Result<(), AtaError> {
        let deadline = timer::ticks() + TIMEOUT_TICKS;
        loop {
            let status = unsafe { self.status.read() };
            if status & STATUS_BSY == 0 {
                if status & (STATUS_ERR | STATUS_DF) != 0 {
                    return Err(self.device_error());
                }
                if status & STATUS_DRQ != 0 {
                    return Ok(());
                }
            }
            if timer::ticks() >= deadline {
                return Err(AtaError::Timeout);
            }
            core::hint::spin_loop();
        }
    }

    fn wait_done(&mut self) -> Result<(), AtaError> {
        let status = self.wait_not_busy()?;
        if status & (STATUS_ERR | STATUS_DF) != 0 {
            return Err(self.device_error());
        }
        Ok(())
    }

    fn device_error(&mut self) -> AtaError {
        let code = unsafe { self.error.read() };
        AtaError::DeviceError(code)
    }
}

pub fn init() -> Result<DiskInfo, AtaError> {
    let mut drive = DRIVE.lock();
    let info = drive.identify()?;
    drive.info = Some(info.clone());
    Ok(info)
}

pub fn info() -> Option<DiskInfo> {
    DRIVE.lock().info.clone()
}

pub fn read_sector(lba: u32, buffer: &mut [u8; SECTOR_SIZE]) -> Result<(), AtaError> {
    DRIVE.lock().read_sector(lba, buffer)
}

pub fn write_sector(lba: u32, buffer: &[u8; SECTOR_SIZE]) -> Result<(), AtaError> {
    DRIVE.lock().write_sector(lba, buffer)
}
