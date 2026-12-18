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

pub const STATUS_HEIGHT: usize = 24;
pub const TEXT_TOP: usize = STATUS_HEIGHT + BORDER;
pub const TEXT_LEFT: usize = BORDER;

pub const BLACK: Color = Color::new(0x00, 0x00, 0x00);
pub const WHITE: Color = Color::new(0xD0, 0xD0, 0xD0);
pub const GREEN: Color = Color::new(0x5F, 0xD7, 0x5F);
pub const RED: Color = Color::new(0xFF, 0x5F, 0x5F);
pub const BLUE: Color = Color::new(0x5F, 0xAF, 0xFF);

static CONSOLE: Mutex<Option<Console>> = Mutex::new(None);

#[derive(Clone, Copy, PartialEq)]
pub struct Color {
    red: u8,
    green: u8,
    blue: u8,
}

impl Color {
    pub const fn new(red: u8, green: u8, blue: u8) -> Color {
        Color { red, green, blue }
    }
}

struct Console {
    buffer: &'static mut [u8],
    info: FrameBufferInfo,
    columns: usize,
    rows: usize,
    column: usize,
    row: usize,
    color: Color,
}

impl Console {
    fn new(framebuffer: FrameBuffer) -> Console {
        let info = framebuffer.info();
        let buffer = framebuffer.into_buffer();
        buffer.fill(0);
        Console {
            buffer,
            info,
            columns: (info.width - 2 * BORDER) / CHAR_WIDTH,
            rows: (info.height - TEXT_TOP - BORDER) / LINE_HEIGHT,
            column: 0,
            row: 0,
            color: WHITE,
        }
    }

    fn clear(&mut self) {
        let start = STATUS_HEIGHT * self.info.stride * self.info.bytes_per_pixel;
        self.buffer[start..].fill(0);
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
                let y = TEXT_TOP + self.row * LINE_HEIGHT;
                self.draw_char(c, x, y, self.color, BLACK);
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
        let y = TEXT_TOP + self.row * LINE_HEIGHT;
        self.draw_char(' ', x, y, self.color, BLACK);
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
        let start = TEXT_TOP * pixel_row_bytes;
        let end = start + self.rows * line_bytes;

        self.buffer.copy_within(start + line_bytes..end, start);
        self.buffer[end - line_bytes..end].fill(0);
    }

    fn draw_char(&mut self, c: char, x: usize, y: usize, color: Color, background: Color) {
        let raster = match glyph(c) {
            Some(raster) => raster,
            None => return,
        };
        for (dy, row) in raster.rows().enumerate() {
            for (dx, intensity) in row.iter().enumerate() {
                let mixed = mix(background, color, *intensity);
                self.write_pixel(x + dx, y + dy, mixed);
            }
        }
    }

    fn write_pixel(&mut self, x: usize, y: usize, color: Color) {
        if x >= self.info.width || y >= self.info.height {
            return;
        }
        let bytes = match self.info.pixel_format {
            PixelFormat::Rgb => [color.red, color.green, color.blue],
            PixelFormat::Bgr => [color.blue, color.green, color.red],
            PixelFormat::U8 => [color.green, 0, 0],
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

fn mix(background: Color, color: Color, intensity: u8) -> Color {
    Color {
        red: mix_channel(background.red, color.red, intensity),
        green: mix_channel(background.green, color.green, intensity),
        blue: mix_channel(background.blue, color.blue, intensity),
    }
}

fn mix_channel(background: u8, value: u8, intensity: u8) -> u8 {
    let intensity = intensity as u16;
    let sum = background as u16 * (255 - intensity) + value as u16 * intensity;
    (sum / 255) as u8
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

pub fn size() -> Option<(usize, usize)> {
    interrupts::without_interrupts(|| {
        CONSOLE
            .lock()
            .as_ref()
            .map(|console| (console.info.width, console.info.height))
    })
}

pub fn text_size() -> Option<(usize, usize)> {
    interrupts::without_interrupts(|| {
        CONSOLE
            .lock()
            .as_ref()
            .map(|console| (console.columns, console.rows))
    })
}

pub fn draw_cell(column: usize, row: usize, c: char, color: Color, background: Color) {
    let x = TEXT_LEFT + column * CHAR_WIDTH;
    let y = TEXT_TOP + row * LINE_HEIGHT;
    interrupts::without_interrupts(|| {
        if let Some(console) = CONSOLE.lock().as_mut() {
            console.draw_char(c, x, y, color, background);
        }
    });
}

pub fn fill_rect(x: usize, y: usize, width: usize, height: usize, color: Color) {
    interrupts::without_interrupts(|| {
        if let Some(console) = CONSOLE.lock().as_mut() {
            for pixel_y in y..y + height {
                for pixel_x in x..x + width {
                    console.write_pixel(pixel_x, pixel_y, color);
                }
            }
        }
    });
}

pub fn draw_text(x: usize, y: usize, text: &str, color: Color, background: Color) {
    let mut char_x = x;
    for c in text.chars() {
        interrupts::without_interrupts(|| {
            if let Some(console) = CONSOLE.lock().as_mut() {
                console.draw_char(c, char_x, y, color, background);
            }
        });
        char_x += CHAR_WIDTH;
    }
}

pub fn skip_lines(count: usize) {
    interrupts::without_interrupts(|| {
        if let Some(console) = CONSOLE.lock().as_mut() {
            for _ in 0..count {
                console.new_line();
            }
        }
    });
}

#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    _print_color(WHITE, args);
}

#[doc(hidden)]
pub fn _print_color(color: Color, args: fmt::Arguments) {
    use core::fmt::Write;
    interrupts::without_interrupts(|| {
        if let Some(console) = CONSOLE.lock().as_mut() {
            console.color = color;
            let _ = console.write_fmt(args);
        }
    });
    crate::serial::_print(args);
}

#[doc(hidden)]
pub fn _print_emergency(args: fmt::Arguments) {
    use core::fmt::Write;
    crate::serial::print_emergency(args);
    let mut guard = match CONSOLE.try_lock() {
        Some(guard) => guard,
        None => return,
    };
    if let Some(console) = guard.as_mut() {
        console.color = RED;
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

macro_rules! print_color {
    ($color:expr, $($arg:tt)*) => {
        $crate::console::_print_color($color, format_args!($($arg)*))
    };
}

macro_rules! print_ok {
    ($($arg:tt)*) => {{
        print_color!($crate::console::GREEN, "[ok] ");
        println!($($arg)*);
    }};
}

macro_rules! print_error {
    ($($arg:tt)*) => {
        print_color!($crate::console::RED, "{}\n", format_args!($($arg)*))
    };
}

macro_rules! print_emergency {
    ($($arg:tt)*) => {
        $crate::console::_print_emergency(format_args!("{}\n", format_args!($($arg)*)))
    };
}
