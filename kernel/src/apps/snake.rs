use super::game::{self, FIELD_TOP, Random};
use crate::console::{self, Color, RED, WHITE};
use crate::keyboard::{self, Key};
use crate::shell::Shell;
use crate::{status, timer};
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

const COLUMNS: usize = 40;
const ROWS: usize = 24;
const CELL: usize = 24;

const START_DELAY: u64 = 12;
const MIN_DELAY: u64 = 5;
const POINTS_PER_LEVEL: u64 = 5;

const FIELD_LIGHT: Color = Color::new(0x1C, 0x1C, 0x1C);
const FIELD_DARK: Color = Color::new(0x14, 0x14, 0x14);
const HEAD_COLOR: Color = Color::new(0xA0, 0xFF, 0x80);
const BODY_COLOR: Color = Color::new(0x40, 0xB0, 0x40);
const FOOD_COLOR: Color = Color::new(0xFF, 0x50, 0x50);

#[derive(Clone, Copy, PartialEq)]
struct Point {
    x: usize,
    y: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    fn opposite(self) -> Direction {
        match self {
            Direction::Up => Direction::Down,
            Direction::Down => Direction::Up,
            Direction::Left => Direction::Right,
            Direction::Right => Direction::Left,
        }
    }
}

enum Outcome {
    GameOver,
    Quit,
}

struct Game {
    body: Vec<Point>,
    direction: Direction,
    next_direction: Direction,
    food: Point,
    score: u64,
    random: Random,
    left: usize,
}

pub fn run(_shell: &mut Shell, _args: &str) {
    let left = match game::field_left("snake", COLUMNS * CELL, ROWS * CELL) {
        Some(left) => left,
        None => return,
    };

    let mut best = 0;
    loop {
        let mut game = Game::new(left);
        let outcome = game.play();
        best = best.max(game.score);
        match outcome {
            Outcome::Quit => break,
            Outcome::GameOver => {
                let message = format!("Game over, score {}. Enter: again, Q: quit", game.score);
                game::show_message(left, &message, RED);
            }
        }
        if !game::wants_again() {
            break;
        }
    }
    console::clear();
    println!("snake: best score {}", best);
}

impl Game {
    fn new(left: usize) -> Game {
        let y = ROWS / 2;
        let x = COLUMNS / 2;
        Game {
            body: vec![Point { x, y }, Point { x: x - 1, y }, Point { x: x - 2, y }],
            direction: Direction::Right,
            next_direction: Direction::Right,
            food: Point { x: x + 5, y },
            score: 0,
            random: Random::new(),
            left,
        }
    }

    fn play(&mut self) -> Outcome {
        self.draw_all();
        loop {
            let deadline = timer::ticks() + self.delay();
            while timer::ticks() < deadline {
                match keyboard::try_read_key() {
                    Some(Key::Char('q')) | Some(Key::Char('Q')) | Some(Key::Escape) => {
                        return Outcome::Quit;
                    }
                    Some(key) => self.turn(key),
                    None => x86_64::instructions::hlt(),
                }
                status::update();
            }
            if !self.step() {
                return Outcome::GameOver;
            }
        }
    }

    fn delay(&self) -> u64 {
        let faster = self.score / POINTS_PER_LEVEL;
        START_DELAY.saturating_sub(faster).max(MIN_DELAY)
    }

    fn turn(&mut self, key: Key) {
        let direction = match key {
            Key::Up | Key::Char('w') | Key::Char('W') => Direction::Up,
            Key::Down | Key::Char('s') | Key::Char('S') => Direction::Down,
            Key::Left | Key::Char('a') | Key::Char('A') => Direction::Left,
            Key::Right | Key::Char('d') | Key::Char('D') => Direction::Right,
            _ => return,
        };
        if direction != self.direction.opposite() {
            self.next_direction = direction;
        }
    }

    fn next_head(&self) -> Option<Point> {
        let Point { x, y } = self.body[0];
        match self.direction {
            Direction::Up if y > 0 => Some(Point { x, y: y - 1 }),
            Direction::Down if y + 1 < ROWS => Some(Point { x, y: y + 1 }),
            Direction::Left if x > 0 => Some(Point { x: x - 1, y }),
            Direction::Right if x + 1 < COLUMNS => Some(Point { x: x + 1, y }),
            _ => None,
        }
    }

    fn step(&mut self) -> bool {
        self.direction = self.next_direction;
        let head = match self.next_head() {
            Some(head) => head,
            None => return false,
        };

        let eats = head == self.food;
        if !eats && let Some(tail) = self.body.pop() {
            self.draw_empty(tail);
        }
        if self.body.contains(&head) {
            return false;
        }

        self.draw_cell(self.body[0], BODY_COLOR);
        self.body.insert(0, head);
        self.draw_cell(head, HEAD_COLOR);

        if eats {
            self.score += 1;
            self.show_score();
            match self.free_cell() {
                Some(food) => self.food = food,
                None => return false,
            }
            self.draw_cell(self.food, FOOD_COLOR);
        }
        true
    }

    fn free_cell(&mut self) -> Option<Point> {
        let count = COLUMNS * ROWS;
        let start = self.random.next(count);
        for i in 0..count {
            let index = (start + i) % count;
            let point = Point {
                x: index % COLUMNS,
                y: index / COLUMNS,
            };
            if !self.body.contains(&point) {
                return Some(point);
            }
        }
        None
    }

    fn draw_all(&self) {
        console::clear();
        self.show_score();
        game::draw_walls(self.left, COLUMNS * CELL, ROWS * CELL);

        for y in 0..ROWS {
            for x in 0..COLUMNS {
                self.draw_empty(Point { x, y });
            }
        }
        for point in &self.body {
            self.draw_cell(*point, BODY_COLOR);
        }
        self.draw_cell(self.body[0], HEAD_COLOR);
        self.draw_cell(self.food, FOOD_COLOR);
    }

    fn draw_empty(&self, point: Point) {
        let color = if (point.x + point.y).is_multiple_of(2) {
            FIELD_LIGHT
        } else {
            FIELD_DARK
        };
        let x = self.left + point.x * CELL;
        let y = FIELD_TOP + point.y * CELL;
        console::fill_rect(x, y, CELL, CELL, color);
    }

    fn draw_cell(&self, point: Point, color: Color) {
        let x = self.left + point.x * CELL;
        let y = FIELD_TOP + point.y * CELL;
        console::fill_rect(x + 1, y + 1, CELL - 2, CELL - 2, color);
    }

    fn show_score(&self) {
        let text = format!("Score: {}   Arrows or WASD: move, Q: quit", self.score);
        game::show_message(self.left, &text, WHITE);
    }
}
