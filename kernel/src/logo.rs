use crate::console::{self, Color, TEXT_LEFT, TEXT_TOP};

const BLOCK: usize = 8;
const LINES: usize = 4;

const ROWS: [&str; 7] = [
    "##### ##### ####  ####  ### ##### #####     ###   ####",
    "#     #     #   # #   #  #    #   #        #   # #    ",
    "#     #     #   # #   #  #    #   #        #   # #    ",
    "####  ####  ####  ####   #    #   ####     #   #  ### ",
    "#     #     # #   # #    #    #   #        #   #     #",
    "#     #     #  #  #  #   #    #   #        #   #     #",
    "#     ##### #   # #   # ###   #   #####     ###  #### ",
];

const COLORS: [Color; 7] = [
    Color::new(0xFF, 0xB0, 0x50),
    Color::new(0xFA, 0xA0, 0x48),
    Color::new(0xF4, 0x90, 0x40),
    Color::new(0xEC, 0x80, 0x38),
    Color::new(0xE2, 0x70, 0x30),
    Color::new(0xD6, 0x60, 0x28),
    Color::new(0xC8, 0x50, 0x20),
];

pub fn draw() {
    for (row, line) in ROWS.iter().enumerate() {
        for (column, c) in line.chars().enumerate() {
            if c == '#' {
                let x = TEXT_LEFT + column * BLOCK;
                let y = TEXT_TOP + row * BLOCK;
                console::fill_rect(x, y, BLOCK - 1, BLOCK - 1, COLORS[row]);
            }
        }
    }
    console::skip_lines(LINES);
}
