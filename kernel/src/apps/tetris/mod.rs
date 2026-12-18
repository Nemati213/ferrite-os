mod board;

use super::game::{self, FIELD_TOP, Random};
use crate::console::{self, BLACK, Color, RED, WHITE};
use crate::keyboard::{self, Key};
use crate::shell::Shell;
use crate::{status, timer};
use alloc::format;
use alloc::string::String;
use board::{Board, COLUMNS, Piece, ROWS};

const CELL: usize = 28;
const PANEL_GAP: usize = 32;
const PANEL_LINE: usize = 24;
const NEXT_TOP: usize = FIELD_TOP + 5 * PANEL_LINE;
const NEXT_LEFT: usize = 3;
const NEXT_COLUMNS: usize = 4;
const NEXT_ROWS: usize = 2;

const START_DELAY: u64 = 50;
const DELAY_STEP: u64 = 5;
const MIN_DELAY: u64 = 5;

const FIELD_COLOR: Color = Color::new(0x18, 0x18, 0x18);
const COLORS: [Color; 7] = [
    Color::new(0x40, 0xD0, 0xE0),
    Color::new(0xF0, 0xD0, 0x40),
    Color::new(0xB0, 0x60, 0xE0),
    Color::new(0x50, 0x70, 0xF0),
    Color::new(0xF0, 0x90, 0x30),
    Color::new(0x50, 0xD0, 0x50),
    Color::new(0xF0, 0x50, 0x50),
];

enum Outcome {
    GameOver,
    Quit,
}

struct Game {
    board: Board,
    shown: [[Option<usize>; COLUMNS]; ROWS],
    left: usize,
}

pub fn run(_shell: &mut Shell, _args: &str) {
    let left = match game::field_left("tetris", COLUMNS * CELL, ROWS * CELL) {
        Some(left) => left,
        None => return,
    };

    let mut best = 0;
    loop {
        let mut game = Game {
            board: Board::new(Random::new()),
            shown: [[None; COLUMNS]; ROWS],
            left,
        };
        let outcome = game.play();
        best = best.max(game.board.score);
        match outcome {
            Outcome::Quit => break,
            Outcome::GameOver => {
                game::show_message(left, "Game over. Enter: again, Q: quit", RED);
            }
        }
        if !game::wants_again() {
            break;
        }
    }
    console::clear();
    println!("tetris: best score {}", best);
}

impl Game {
    fn play(&mut self) -> Outcome {
        self.draw_background();
        self.draw();
        loop {
            let deadline = timer::ticks() + self.delay();
            while timer::ticks() < deadline {
                match keyboard::try_read_key() {
                    Some(Key::Char('q')) | Some(Key::Char('Q')) | Some(Key::Escape) => {
                        return Outcome::Quit;
                    }
                    Some(key) => {
                        let alive = self.handle_key(key);
                        self.draw();
                        if !alive {
                            return Outcome::GameOver;
                        }
                    }
                    None => x86_64::instructions::hlt(),
                }
                status::update();
            }
            let alive = self.board.step();
            self.draw();
            if !alive {
                return Outcome::GameOver;
            }
        }
    }

    fn delay(&self) -> u64 {
        let faster = (self.board.level() - 1) * DELAY_STEP;
        START_DELAY.saturating_sub(faster).max(MIN_DELAY)
    }

    fn handle_key(&mut self, key: Key) -> bool {
        match key {
            Key::Left | Key::Char('a') | Key::Char('A') => self.board.shift(-1),
            Key::Right | Key::Char('d') | Key::Char('D') => self.board.shift(1),
            Key::Up | Key::Char('w') | Key::Char('W') => self.board.rotate(),
            Key::Down | Key::Char('s') | Key::Char('S') => return self.board.step(),
            Key::Char(' ') => return self.board.drop_down(),
            _ => {}
        }
        true
    }

    fn draw_background(&self) {
        console::clear();
        game::show_message(
            self.left,
            "Left, Right: move   Up: rotate   Down, Space: drop   Q: quit",
            WHITE,
        );
        game::draw_walls(self.left, COLUMNS * CELL, ROWS * CELL);
        for y in 0..ROWS {
            for x in 0..COLUMNS {
                self.draw_cell(x, y, None);
            }
        }
    }

    fn draw(&mut self) {
        let mut wanted = self.board.field;
        for (x, y) in self.board.piece.cells() {
            if y >= 0 {
                wanted[y as usize][x as usize] = Some(self.board.piece.shape);
            }
        }
        for (y, row) in wanted.iter().enumerate() {
            for (x, cell) in row.iter().enumerate() {
                if self.shown[y][x] != *cell {
                    self.draw_cell(x, y, *cell);
                }
            }
        }
        self.shown = wanted;
        self.draw_panel();
    }

    fn draw_cell(&self, x: usize, y: usize, shape: Option<usize>) {
        draw_block(self.left + x * CELL, FIELD_TOP + y * CELL, shape);
    }

    fn draw_panel(&self) {
        let left = self.left + COLUMNS * CELL + PANEL_GAP;
        let lines = [
            format!("Score: {:<10}", self.board.score),
            format!("Lines: {:<10}", self.board.lines),
            format!("Level: {:<10}", self.board.level()),
            String::from("Next:"),
        ];
        for (i, line) in lines.iter().enumerate() {
            console::draw_text(left, FIELD_TOP + i * PANEL_LINE, line, WHITE, BLACK);
        }

        let mut preview = [[None; NEXT_COLUMNS]; NEXT_ROWS];
        let next = Piece::new(self.board.next_shape);
        for (x, y) in next.cells() {
            preview[y as usize][x as usize - NEXT_LEFT] = Some(next.shape);
        }
        for (y, row) in preview.iter().enumerate() {
            for (x, shape) in row.iter().enumerate() {
                draw_block(left + x * CELL, NEXT_TOP + y * CELL, *shape);
            }
        }
    }
}

fn draw_block(x: usize, y: usize, shape: Option<usize>) {
    let color = match shape {
        Some(shape) => COLORS[shape],
        None => FIELD_COLOR,
    };
    console::fill_rect(x + 1, y + 1, CELL - 2, CELL - 2, color);
}
