use bootloader_api::info::{FrameBuffer, FrameBufferInfo, PixelFormat};
use core::fmt;
use noto_sans_mono_bitmap::{
    FontWeight, RasterHeight, RasterizedChar, get_raster, get_raster_width,
};
use spin::Mutex;
use x86_64::instructions::interrupts;

const FONT_WEIGHT: FontWeight = FontWeight::Regular;
const FONT_HEIGHT: RasterHeight = RasterHeight::Size16;
const CHAR_WIDTH: usize = get_raster_width(FONT_WEIGHT, FONT_HEIGHT);
const LINE_HEIGHT: usize = FONT_HEIGHT.val() + 2;
const BORDER: usize = 8;

const FOREGROUND: Color = Color {
    red: 0xD0,
    green: 0xD0,
    blue: 0xD0,
};

static CONSOLE: Mutex<Option<Console>> = Mutex::new(None);

#[derive(Clone, Copy)]
struct Color {
    red: u8,
    green: u8,
    blue: u8,
}

struct Console {
    buffer: &'static mut [u8],
    info: FrameBufferInfo,
    columns: usize,
    rows: usize,
    column: usize,
    row: usize,
}

impl Console {
    fn new(framebuffer: FrameBuffer) -> Console {
        let info = framebuffer.info();
        let buffer = framebuffer.into_buffer();
        let mut console = Console {
            buffer,
            info,
            columns: (info.width - 2 * BORDER) / CHAR_WIDTH,
            rows: (info.height - 2 * BORDER) / LINE_HEIGHT,
            column: 0,
            row: 0,
        };
        console.clear();
        console
    }

    fn clear(&mut self) {
        self.buffer.fill(0);
        self.column = 0;
        self.row = 0;
    }

    fn write_char(&mut self, c: char) {
        match c {
            '\n' => self.new_line(),
            '\r' => self.column = 0,
            '\x08' => self.backspace(),
            _ => {
                if self.column >= self.columns {
                    self.new_line();
                }
                let x = BORDER + self.column * CHAR_WIDTH;
                let y = BORDER + self.row * LINE_HEIGHT;
                self.draw_char(c, x, y);
                self.column += 1;
            }
        }
    }

    fn backspace(&mut self) {
        if self.column == 0 {
            if self.row == 0 {
                return;
            }
            self.row -= 1;
            self.column = self.columns;
        }
        self.column -= 1;
        let x = BORDER + self.column * CHAR_WIDTH;
        let y = BORDER + self.row * LINE_HEIGHT;
        self.draw_char(' ', x, y);
    }

    fn new_line(&mut self) {
        self.column = 0;
        if self.row + 1 < self.rows {
            self.row += 1;
        } else {
            self.scroll();
        }
    }

    fn scroll(&mut self) {
        let pixel_row_bytes = self.info.stride * self.info.bytes_per_pixel;
        let line_bytes = LINE_HEIGHT * pixel_row_bytes;
        let start = BORDER * pixel_row_bytes;
        let end = start + self.rows * line_bytes;

        self.buffer.copy_within(start + line_bytes..end, start);
        self.buffer[end - line_bytes..end].fill(0);
    }

    fn draw_char(&mut self, c: char, x: usize, y: usize) {
        let raster = match glyph(c) {
            Some(raster) => raster,
            None => return,
        };
        for (dy, row) in raster.rows().enumerate() {
            for (dx, intensity) in row.iter().enumerate() {
                self.write_pixel(x + dx, y + dy, FOREGROUND, *intensity);
            }
        }
    }

    fn write_pixel(&mut self, x: usize, y: usize, color: Color, intensity: u8) {
        let red = scale(color.red, intensity);
        let green = scale(color.green, intensity);
        let blue = scale(color.blue, intensity);

        let bytes = match self.info.pixel_format {
            PixelFormat::Rgb => [red, green, blue],
            PixelFormat::Bgr => [blue, green, red],
            PixelFormat::U8 => [intensity, 0, 0],
            _ => return,
        };

        let offset = (y * self.info.stride + x) * self.info.bytes_per_pixel;
        let count = self.info.bytes_per_pixel.min(3);
        self.buffer[offset..offset + count].copy_from_slice(&bytes[..count]);
    }
}

impl fmt::Write for Console {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for c in s.chars() {
            self.write_char(c);
        }
        Ok(())
    }
}

fn glyph(c: char) -> Option<RasterizedChar> {
    match get_raster(c, FONT_WEIGHT, FONT_HEIGHT) {
        Some(raster) => Some(raster),
        None => get_raster('?', FONT_WEIGHT, FONT_HEIGHT),
    }
}

fn scale(value: u8, intensity: u8) -> u8 {
    (value as u16 * intensity as u16 / 255) as u8
}

pub fn init(framebuffer: FrameBuffer) {
    *CONSOLE.lock() = Some(Console::new(framebuffer));
}

pub fn clear() {
    interrupts::without_interrupts(|| {
        if let Some(console) = CONSOLE.lock().as_mut() {
            console.clear();
        }
    });
}

#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    use core::fmt::Write;
    interrupts::without_interrupts(|| {
        if let Some(console) = CONSOLE.lock().as_mut() {
            let _ = console.write_fmt(args);
        }
    });
    crate::serial::_print(args);
}

pub fn print_panic(args: fmt::Arguments) {
    use core::fmt::Write;
    let mut guard = match CONSOLE.try_lock() {
        Some(guard) => guard,
        None => return,
    };
    if let Some(console) = guard.as_mut() {
        let _ = console.write_fmt(args);
    }
}

macro_rules! print {
    ($($arg:tt)*) => {
        $crate::console::_print(format_args!($($arg)*))
    };
}

macro_rules! println {
    () => {
        print!("\n")
    };
    ($($arg:tt)*) => {
        print!("{}\n", format_args!($($arg)*))
    };
}
