use crate::console::{self, BLACK, Color, WHITE};
use alloc::vec;
use alloc::vec::Vec;

pub const BAR_COLOR: Color = Color::new(0xFF, 0xFF, 0xFF);
pub const BAR_BACKGROUND: Color = Color::new(0x30, 0x30, 0x40);

#[derive(Clone, Copy, PartialEq)]
struct Cell {
    c: char,
    color: Color,
    background: Color,
}

const EMPTY_CELL: Cell = Cell {
    c: ' ',
    color: WHITE,
    background: BLACK,
};

pub struct Screen {
    pub columns: usize,
    pub rows: usize,
    cells: Vec<Cell>,
}

impl Screen {
    pub fn new() -> Option<Screen> {
        let (columns, rows) = console::text_size()?;
        Some(Screen {
            columns,
            rows,
            cells: vec![EMPTY_CELL; columns * rows],
        })
    }

    pub fn draw_row(&mut self, row: usize, text: &str, color: Color, background: Color) {
        self.draw_part(row, 0, self.columns, text, color, background);
    }

    pub fn draw_part(
        &mut self,
        row: usize,
        start: usize,
        end: usize,
        text: &str,
        color: Color,
        background: Color,
    ) {
        let mut chars = text.chars();
        for column in start..end {
            let c = chars.next().unwrap_or(' ');
            let cell = Cell {
                c,
                color,
                background,
            };
            self.draw_cell(column, row, cell);
        }
    }

    pub fn draw_cursor(&mut self, column: usize, row: usize) {
        let mut cell = self.cells[row * self.columns + column];
        cell.color = BLACK;
        cell.background = WHITE;
        self.draw_cell(column, row, cell);
    }

    fn draw_cell(&mut self, column: usize, row: usize, cell: Cell) {
        let index = row * self.columns + column;
        if self.cells[index] != cell {
            console::draw_cell(column, row, cell.c, cell.color, cell.background);
            self.cells[index] = cell;
        }
    }
}
