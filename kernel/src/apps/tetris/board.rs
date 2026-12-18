use crate::apps::game::Random;

pub const COLUMNS: usize = 10;
pub const ROWS: usize = 20;

const LINES_PER_LEVEL: u64 = 10;
const SHAPE_COUNT: usize = 7;

struct Shape {
    size: i32,
    top: i32,
    blocks: [(i32, i32); 4],
}

const SHAPES: [Shape; SHAPE_COUNT] = [
    Shape {
        size: 4,
        top: -1,
        blocks: [(0, 1), (1, 1), (2, 1), (3, 1)],
    },
    Shape {
        size: 2,
        top: 0,
        blocks: [(0, 0), (1, 0), (0, 1), (1, 1)],
    },
    Shape {
        size: 3,
        top: 0,
        blocks: [(1, 0), (0, 1), (1, 1), (2, 1)],
    },
    Shape {
        size: 3,
        top: 0,
        blocks: [(0, 0), (0, 1), (1, 1), (2, 1)],
    },
    Shape {
        size: 3,
        top: 0,
        blocks: [(2, 0), (0, 1), (1, 1), (2, 1)],
    },
    Shape {
        size: 3,
        top: 0,
        blocks: [(1, 0), (2, 0), (0, 1), (1, 1)],
    },
    Shape {
        size: 3,
        top: 0,
        blocks: [(0, 0), (1, 0), (1, 1), (2, 1)],
    },
];

#[derive(Clone, Copy)]
pub struct Piece {
    pub shape: usize,
    blocks: [(i32, i32); 4],
    x: i32,
    y: i32,
}

impl Piece {
    pub fn new(shape: usize) -> Piece {
        Piece {
            shape,
            blocks: SHAPES[shape].blocks,
            x: (COLUMNS as i32 - SHAPES[shape].size) / 2,
            y: SHAPES[shape].top,
        }
    }

    pub fn cells(&self) -> [(i32, i32); 4] {
        let mut cells = self.blocks;
        for cell in &mut cells {
            cell.0 += self.x;
            cell.1 += self.y;
        }
        cells
    }

    fn moved(&self, dx: i32, dy: i32) -> Piece {
        let mut piece = *self;
        piece.x += dx;
        piece.y += dy;
        piece
    }

    fn rotated(&self) -> Piece {
        let mut piece = *self;
        let size = SHAPES[self.shape].size;
        for block in &mut piece.blocks {
            let (x, y) = *block;
            *block = (size - 1 - y, x);
        }
        piece
    }
}

pub struct Board {
    pub field: [[Option<usize>; COLUMNS]; ROWS],
    pub piece: Piece,
    pub next_shape: usize,
    pub score: u64,
    pub lines: u64,
    random: Random,
}

impl Board {
    pub fn new(mut random: Random) -> Board {
        let piece = Piece::new(random.next(SHAPE_COUNT));
        let next_shape = random.next(SHAPE_COUNT);
        Board {
            field: [[None; COLUMNS]; ROWS],
            piece,
            next_shape,
            score: 0,
            lines: 0,
            random,
        }
    }

    pub fn level(&self) -> u64 {
        self.lines / LINES_PER_LEVEL + 1
    }

    fn fits(&self, piece: &Piece) -> bool {
        for (x, y) in piece.cells() {
            if x < 0 || x >= COLUMNS as i32 || y >= ROWS as i32 {
                return false;
            }
            if y >= 0 && self.field[y as usize][x as usize].is_some() {
                return false;
            }
        }
        true
    }

    fn try_place(&mut self, piece: Piece) -> bool {
        if self.fits(&piece) {
            self.piece = piece;
            return true;
        }
        false
    }

    pub fn shift(&mut self, dx: i32) {
        self.try_place(self.piece.moved(dx, 0));
    }

    pub fn rotate(&mut self) {
        let rotated = self.piece.rotated();
        for dx in [0, -1, 1, -2, 2] {
            if self.try_place(rotated.moved(dx, 0)) {
                return;
            }
        }
    }

    pub fn step(&mut self) -> bool {
        if self.try_place(self.piece.moved(0, 1)) {
            return true;
        }
        self.lock()
    }

    pub fn drop_down(&mut self) -> bool {
        while self.try_place(self.piece.moved(0, 1)) {}
        self.lock()
    }

    fn lock(&mut self) -> bool {
        for (x, y) in self.piece.cells() {
            if y < 0 {
                return false;
            }
            self.field[y as usize][x as usize] = Some(self.piece.shape);
        }

        let removed = self.remove_full_lines();
        let points = match removed {
            0 => 0,
            1 => 100,
            2 => 300,
            3 => 500,
            _ => 800,
        };
        self.score += points * self.level();
        self.lines += removed;

        let next = Piece::new(self.next_shape);
        self.next_shape = self.random.next(SHAPE_COUNT);
        self.try_place(next)
    }

    fn remove_full_lines(&mut self) -> u64 {
        let mut removed = 0;
        for y in 0..ROWS {
            if self.field[y].iter().all(|cell| cell.is_some()) {
                for above in (0..y).rev() {
                    self.field[above + 1] = self.field[above];
                }
                self.field[0] = [None; COLUMNS];
                removed += 1;
            }
        }
        removed
    }
}
