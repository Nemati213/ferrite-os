use crate::console::{self, BLACK, Color, TEXT_TOP};
use crate::keyboard::{self, Key};
use crate::timer;
use alloc::format;

pub const FIELD_TOP: usize = TEXT_TOP + 32;

const WALL: usize = 4;
const WALL_COLOR: Color = Color::new(0xC8, 0x50, 0x20);
const MESSAGE_WIDTH: usize = 80;

pub struct Random {
    state: u64,
}

impl Random {
    pub fn new() -> Random {
        Random {
            state: timer::ticks(),
        }
    }

    pub fn next(&mut self, limit: usize) -> usize {
        self.state = self
            .state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.state >> 33) as usize % limit
    }
}

pub fn field_left(name: &str, width: usize, height: usize) -> Option<usize> {
    let (screen_width, screen_height) = match console::size() {
        Some(size) => size,
        None => {
            print_error!("{}: no screen", name);
            return None;
        }
    };
    if screen_width < width + 2 * WALL || screen_height < FIELD_TOP + height + WALL {
        print_error!("{}: the screen is too small", name);
        return None;
    }
    Some((screen_width - width) / 2)
}

pub fn draw_walls(left: usize, width: usize, height: usize) {
    let outer_left = left - WALL;
    let outer_width = width + 2 * WALL;
    console::fill_rect(outer_left, FIELD_TOP - WALL, outer_width, WALL, WALL_COLOR);
    console::fill_rect(
        outer_left,
        FIELD_TOP + height,
        outer_width,
        WALL,
        WALL_COLOR,
    );
    console::fill_rect(outer_left, FIELD_TOP, WALL, height, WALL_COLOR);
    console::fill_rect(left + width, FIELD_TOP, WALL, height, WALL_COLOR);
}

pub fn show_message(left: usize, text: &str, color: Color) {
    let padded = format!("{:<width$}", text, width = MESSAGE_WIDTH);
    console::draw_text(left, TEXT_TOP, &padded, color, BLACK);
}

pub fn wants_again() -> bool {
    loop {
        match keyboard::read_key() {
            Key::Char('\n') => return true,
            Key::Char('q') | Key::Char('Q') | Key::Escape => return false,
            _ => {}
        }
    }
}
