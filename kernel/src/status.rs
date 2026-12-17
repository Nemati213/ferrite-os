use crate::console::{self, Color, STATUS_HEIGHT, TEXT_LEFT};
use crate::memory::frames::FRAME_SIZE;
use crate::{memory, timer};
use alloc::format;
use alloc::string::String;
use core::sync::atomic::{AtomicU64, Ordering};
use fs::Usage;
use spin::Mutex;

const TEXT_Y: usize = 4;
const TEXT_WIDTH: usize = 130;
const MIB: u64 = 1024 * 1024;

const TEXT_COLOR: Color = Color::new(0xFF, 0xFF, 0xFF);
const BACKGROUND: Color = Color::new(0x8C, 0x3A, 0x14);

static LAST_SECOND: AtomicU64 = AtomicU64::new(0);
static DISK_USAGE: Mutex<Option<Usage>> = Mutex::new(None);

pub fn init() {
    if let Some((width, _)) = console::size() {
        console::fill_rect(0, 0, width, STATUS_HEIGHT, BACKGROUND);
    }
    draw();
}

pub fn set_disk_usage(usage: Option<Usage>) {
    *DISK_USAGE.lock() = usage;
    draw();
}

pub fn update() {
    let second = timer::ticks() / timer::TICKS_PER_SECOND;
    if LAST_SECOND.swap(second, Ordering::Relaxed) != second {
        draw();
    }
}

fn draw() {
    let stats = memory::stats();
    let text = format!(
        "Ferrite OS | up {} | heap {} bytes of {} KiB | memory {} of {} MiB free | {}",
        timer::uptime_text(),
        stats.heap_used,
        stats.heap_size / 1024,
        stats.free_frames * FRAME_SIZE / MIB,
        stats.total_frames * FRAME_SIZE / MIB,
        disk_text()
    );
    let padded = format!("{:<width$}", text, width = TEXT_WIDTH);
    console::draw_text(TEXT_LEFT, TEXT_Y, &padded, TEXT_COLOR, BACKGROUND);
}

fn disk_text() -> String {
    match DISK_USAGE.lock().as_ref() {
        Some(usage) => format!(
            "disk {} of {} blocks, {} of {} inodes",
            usage.used_blocks, usage.total_blocks, usage.used_inodes, usage.total_inodes
        ),
        None => String::from("disk not mounted"),
    }
}
