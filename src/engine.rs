use std::time::Duration;

use crate::tetromino::{Colors, Tetromino, TetrominoShape};
use crate::utils::Vec2;

pub const GAME_SIZE: Vec2<usize> = Vec2 { x: 10, y: 22 };
pub const PREVIEW_QUEUE_SIZE: usize = 5;
pub const SPAWN_POS: Vec2<isize> = Vec2 { x: 3, y: 0 };

#[derive(Clone, Copy)]
pub struct ActivePiece {
    pub pos: Vec2<isize>,
    pub tetromino: Tetromino,
}

#[derive(Clone, Copy)]
pub struct GameBoard {
    pub grid: [[Option<Colors>; GAME_SIZE.x]; GAME_SIZE.y],
    pub active_piece: Option<ActivePiece>,
    pub flash_rows: [bool; GAME_SIZE.y],
}

impl GameBoard {
    pub fn new() -> Self {
        Self {
            grid: [[None; GAME_SIZE.x]; GAME_SIZE.y],
            active_piece: None,
            flash_rows: [false; GAME_SIZE.y],
        }
    }

    pub fn draw_to_board(&mut self, pos: Vec2<isize>, tetromino: Tetromino) {
        for (block_y, block_x) in tetromino.blocks.iter() {
            let Some(grid_y) = block_y.checked_add_signed(pos.y) else {
                continue;
            };
            let Some(grid_x) = block_x.checked_add_signed(pos.x) else {
                continue;
            };
            if grid_y >= GAME_SIZE.y || grid_x >= GAME_SIZE.x {
                continue;
            }
            self.grid[grid_y][grid_x] = Some(tetromino.color);
        }
    }

    pub fn is_valid_position(&self, pos: Vec2<isize>, tetromino: Tetromino) -> bool {
        tetromino.blocks.iter().all(|(block_y, block_x)| {
            let Some(grid_y) = block_y.checked_add_signed(pos.y) else {
                return false;
            };
            let Some(grid_x) = block_x.checked_add_signed(pos.x) else {
                return false;
            };
            if grid_y >= GAME_SIZE.y || grid_x >= GAME_SIZE.x {
                return false;
            }
            self.grid[grid_y][grid_x].is_none()
        })
    }

    pub fn clear_full_lines(&mut self) -> usize {
        let mut write_y = GAME_SIZE.y as isize - 1;
        let mut cleared = 0usize;

        for read_y in (0..GAME_SIZE.y).rev() {
            let is_full = self.grid[read_y].iter().all(|cell| cell.is_some());
            if is_full {
                cleared += 1;
                continue;
            }

            let write_idx = write_y as usize;
            if write_idx != read_y {
                self.grid[write_idx] = self.grid[read_y];
            }
            write_y -= 1;
        }

        while write_y >= 0 {
            self.grid[write_y as usize] = [None; GAME_SIZE.x];
            write_y -= 1;
        }

        cleared
    }

    pub fn full_rows(&self) -> Vec<usize> {
        (0..GAME_SIZE.y)
            .filter(|row| self.grid[*row].iter().all(|cell| cell.is_some()))
            .collect()
    }

    pub fn set_flash_rows(&mut self, rows: &[usize]) {
        self.flash_rows = [false; GAME_SIZE.y];
        for row in rows {
            if *row < GAME_SIZE.y {
                self.flash_rows[*row] = true;
            }
        }
    }

    pub fn clear_flash_rows(&mut self) {
        self.flash_rows = [false; GAME_SIZE.y];
    }

    pub fn ghost_position(&self, active_piece: ActivePiece) -> Vec2<isize> {
        let mut ghost_pos = active_piece.pos;
        loop {
            let candidate = Vec2::new(ghost_pos.x, ghost_pos.y + 1);
            if self.is_valid_position(candidate, active_piece.tetromino) {
                ghost_pos = candidate;
            } else {
                break;
            }
        }
        ghost_pos
    }
}

pub fn score_for_line_clear_count(lines: usize) -> u32 {
    match lines {
        1 => 100,
        2 => 300,
        3 => 500,
        4 => 800,
        _ => 0,
    }
}

pub fn score_for_soft_drop_cells(cells: usize) -> u32 {
    cells as u32
}

pub fn score_for_firm_drop_cells(cells: usize) -> u32 {
    (cells as u32) * 2
}

pub fn combo_display(combo_streak: i32) -> u32 {
    combo_streak.max(0) as u32
}

pub fn level_for_lines(lines: u32) -> u32 {
    (lines / 10) + 1
}

pub fn gravity_frame_rate_for_level(level: u32) -> Duration {
    let level_index = level.saturating_sub(1);
    let ms = 1000u64.saturating_sub((level_index as u64) * 75).max(100);
    Duration::from_millis(ms)
}

pub fn lock_delay_duration() -> Duration {
    Duration::from_millis(500)
}

pub fn refill_bag_if_needed(shape_bag: &mut Vec<TetrominoShape>) {
    if shape_bag.is_empty() {
        *shape_bag = TetrominoShape::shuffled_bag().to_vec();
    }
}
