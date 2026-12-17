use alloc::format;
use alloc::string::String;
use core::sync::atomic::{AtomicU64, Ordering};
use x86_64::instructions::port::Port;

pub const TICKS_PER_SECOND: u64 = 100;

const PIT_FREQUENCY: u64 = 1_193_182;
const PIT_CHANNEL0: u16 = 0x40;
const PIT_COMMAND: u16 = 0x43;
const PIT_MODE_SQUARE_WAVE: u8 = 0x36;

static TICKS: AtomicU64 = AtomicU64::new(0);

pub fn init() {
    let divisor = (PIT_FREQUENCY / TICKS_PER_SECOND) as u16;
    let mut command: Port<u8> = Port::new(PIT_COMMAND);
    let mut channel0: Port<u8> = Port::new(PIT_CHANNEL0);
    unsafe {
        command.write(PIT_MODE_SQUARE_WAVE);
        channel0.write((divisor & 0xFF) as u8);
        channel0.write((divisor >> 8) as u8);
    }
}

pub fn tick() {
    TICKS.fetch_add(1, Ordering::Relaxed);
}

pub fn ticks() -> u64 {
    TICKS.load(Ordering::Relaxed)
}

pub fn uptime_text() -> String {
    let seconds = ticks() / TICKS_PER_SECOND;
    let hours = seconds / 3600;
    let minutes = seconds / 60 % 60;
    format!("{:02}:{:02}:{:02}", hours, minutes, seconds % 60)
}
