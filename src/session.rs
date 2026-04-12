use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::engine::{self, ActivePiece, GameBoard, PREVIEW_QUEUE_SIZE, SPAWN_POS};
use crate::tetromino::{MoveDirection, Tetromino, TetrominoRotation, TetrominoShape};
use crate::utils::Vec2;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SessionPhase {
    Start,
    Playing,
    GameOver,
}

pub struct RotationAttempt {
    pub success: bool,
    pub debug_text: String,
}

pub struct GameSession {
    game_board: GameBoard,
    phase: SessionPhase,
    status_text: String,
    score: u32,
    lines_cleared: u32,
    combo_streak: i32,
    back_to_back_active: bool,
    shape_bag: Vec<TetrominoShape>,
    next_queue: VecDeque<TetrominoShape>,
    held_shape: Option<TetrominoShape>,
    hold_used_this_turn: bool,
    grounded_since: Option<Instant>,
    line_flash_started: Option<Instant>,
}

impl GameSession {
    pub fn new() -> Self {
        Self {
            game_board: GameBoard::new(),
            phase: SessionPhase::Start,
            status_text: String::from("Press Enter to start"),
            score: 0,
            lines_cleared: 0,
            combo_streak: -1,
            back_to_back_active: false,
            shape_bag: Vec::new(),
            next_queue: VecDeque::new(),
            held_shape: None,
            hold_used_this_turn: false,
            grounded_since: None,
            line_flash_started: None,
        }
    }

    pub fn board(&self) -> GameBoard {
        self.game_board
    }

    pub fn phase(&self) -> SessionPhase {
        self.phase
    }

    pub fn status_text(&self) -> &str {
        &self.status_text
    }

    pub fn score(&self) -> u32 {
        self.score
    }

    pub fn lines_cleared(&self) -> u32 {
        self.lines_cleared
    }

    pub fn combo_display(&self) -> u32 {
        engine::combo_display(self.combo_streak)
    }

    pub fn back_to_back_active(&self) -> bool {
        self.back_to_back_active
    }

    pub fn held_shape(&self) -> Option<TetrominoShape> {
        self.held_shape
    }

    pub fn next_queue(&self) -> &VecDeque<TetrominoShape> {
        &self.next_queue
    }

    pub fn current_level(&self) -> u32 {
        engine::level_for_lines(self.lines_cleared)
    }

    pub fn gravity_frame_rate(&self) -> Duration {
        engine::gravity_frame_rate_for_level(self.current_level())
    }

    pub fn active_piece(&self) -> Option<ActivePiece> {
        self.game_board.active_piece
    }

    pub fn set_active_piece(&mut self, active_piece: Option<ActivePiece>) {
        self.game_board.active_piece = active_piece;
    }

    pub fn next_shape(&mut self) -> TetrominoShape {
        self.refill_preview_queue();
        let shape = self
            .next_queue
            .pop_front()
            .expect("preview queue should contain at least one shape");
        self.refill_preview_queue();
        shape
    }

    pub fn reset_run(&mut self) {
        self.game_board = GameBoard::new();
        self.score = 0;
        self.lines_cleared = 0;
        self.combo_streak = -1;
        self.back_to_back_active = false;
        self.shape_bag.clear();
        self.next_queue.clear();
        self.held_shape = None;
        self.hold_used_this_turn = false;
        self.grounded_since = None;
        self.line_flash_started = None;
        self.status_text = String::from("Run started");
        self.phase = SessionPhase::Playing;
        self.spawn_piece();
    }

    pub fn hold_active_piece(&mut self) -> bool {
        if self.hold_used_this_turn {
            return false;
        }
        let Some(active_piece) = self.game_board.active_piece else {
            return false;
        };

        let current_shape = active_piece.tetromino.shape;
        let replacement_shape = if let Some(held_shape) = self.held_shape {
            held_shape
        } else {
            self.next_shape()
        };

        if !self.spawn_piece_from_shape(replacement_shape) {
            return false;
        }

        self.held_shape = Some(current_shape);
        self.hold_used_this_turn = true;
        true
    }

    pub fn try_move_active_piece(&mut self, dx: isize, dy: isize) -> bool {
        let Some(active_piece) = self.game_board.active_piece else {
            return false;
        };

        let new_pos = Vec2::new(active_piece.pos.x + dx, active_piece.pos.y + dy);
        if self
            .game_board
            .is_valid_position(new_pos, active_piece.tetromino)
        {
            self.game_board.active_piece = Some(ActivePiece {
                pos: new_pos,
                tetromino: active_piece.tetromino,
            });
            self.grounded_since = None;
            self.refresh_grounded_since();
            true
        } else {
            if dy > 0 {
                self.refresh_grounded_since();
            }
            false
        }
    }

    pub fn try_rotate_active_piece(&mut self, direction: MoveDirection) -> Option<RotationAttempt> {
        let active_piece = self.game_board.active_piece?;
        let new_tetromino = active_piece.tetromino.rotate(direction);
        let from = active_piece.tetromino.rotation;
        let to = new_tetromino.rotation;
        let kicks = active_piece.tetromino.srs_kicks(direction);
        let mut attempts = Vec::new();

        for (dx, dy) in kicks {
            let Some(candidate_pos) = Self::try_offset_position(active_piece.pos, *dx, *dy) else {
                attempts.push(format!("({:+},{:+}) -> out", *dx, *dy));
                continue;
            };
            let valid = self
                .game_board
                .is_valid_position(candidate_pos, new_tetromino);
            attempts.push(format!(
                "({:+},{:+}) -> {}",
                *dx,
                *dy,
                if valid { "ok" } else { "blocked" }
            ));

            if valid {
                self.game_board.active_piece = Some(ActivePiece {
                    pos: candidate_pos,
                    tetromino: new_tetromino,
                });
                self.grounded_since = None;
                self.refresh_grounded_since();
                return Some(RotationAttempt {
                    success: true,
                    debug_text: format!(
                        "Kick {} {:?}->{:?}: success\n{}",
                        Self::rotation_direction_name(direction),
                        from,
                        to,
                        attempts.join("\n")
                    ),
                });
            }
        }

        Some(RotationAttempt {
            success: false,
            debug_text: format!(
                "Kick {} {:?}->{:?}: failed\n{}",
                Self::rotation_direction_name(direction),
                from,
                to,
                attempts.join("\n")
            ),
        })
    }

    pub fn firm_drop_distance(&self) -> usize {
        let Some(active_piece) = self.game_board.active_piece else {
            return 0;
        };
        let ghost_pos = self.game_board.ghost_position(active_piece);
        (ghost_pos.y - active_piece.pos.y).max(0) as usize
    }

    pub fn apply_firm_drop(&mut self) -> usize {
        let Some(active_piece) = self.game_board.active_piece else {
            return 0;
        };
        let ghost_pos = self.game_board.ghost_position(active_piece);
        let dropped_cells = (ghost_pos.y - active_piece.pos.y).max(0) as usize;
        self.game_board.active_piece = Some(ActivePiece {
            pos: ghost_pos,
            tetromino: active_piece.tetromino,
        });
        dropped_cells
    }

    pub fn soft_drop(&mut self) -> bool {
        if self.try_move_active_piece(0, 1) {
            self.score += engine::score_for_soft_drop_cells(1);
            true
        } else {
            false
        }
    }

    pub fn firm_drop_and_lock(&mut self) -> usize {
        let dropped_cells = self.apply_firm_drop();
        self.score += engine::score_for_firm_drop_cells(dropped_cells);
        if self.game_board.active_piece.is_some() {
            self.lock_active_piece_and_spawn();
        }
        dropped_cells
    }

    pub fn lock_active_piece_and_spawn(&mut self) {
        if let Some(active_piece) = self.game_board.active_piece {
            self.game_board
                .draw_to_board(active_piece.pos, active_piece.tetromino);
            self.game_board.active_piece = None;
            let full_rows = self.game_board.full_rows();
            if full_rows.is_empty() {
                self.apply_line_clear_outcome(0);
                self.spawn_piece();
            } else {
                self.game_board.set_flash_rows(&full_rows);
                self.line_flash_started = Some(Instant::now());
            }
        }
    }

    pub fn update_line_clear_animation(&mut self) -> bool {
        let Some(started_at) = self.line_flash_started else {
            return false;
        };
        if started_at.elapsed() < Self::line_flash_duration() {
            return false;
        }

        let cleared = self.game_board.clear_full_lines();
        self.game_board.clear_flash_rows();
        self.line_flash_started = None;
        let gained = self.apply_line_clear_outcome(cleared);
        self.status_text = format!(
            "Cleared {cleared} line(s) (+{gained})\nScore: {}\nLines: {}\nCombo: {}\nB2B: {}",
            self.score,
            self.lines_cleared,
            self.combo_display(),
            if self.back_to_back_active {
                "on"
            } else {
                "off"
            }
        );
        self.spawn_piece();
        true
    }

    pub fn step_gravity(&mut self) -> bool {
        if self.phase != SessionPhase::Playing {
            return false;
        }
        if self.game_board.active_piece.is_none() {
            return false;
        }

        if self.try_move_active_piece(0, 1) {
            return true;
        }

        if let Some(grounded_since) = self.grounded_since {
            if Self::should_lock_now(grounded_since, engine::lock_delay_duration()) {
                self.lock_active_piece_and_spawn();
            }
        }
        true
    }

    pub fn apply_line_clear_outcome(&mut self, lines: usize) -> u32 {
        if lines == 0 {
            self.combo_streak = -1;
            return 0;
        }

        self.lines_cleared += lines as u32;
        self.combo_streak += 1;

        let base = engine::score_for_line_clear_count(lines);
        let combo_bonus = if self.combo_streak > 0 {
            (self.combo_streak as u32) * 50
        } else {
            0
        };

        let qualifies_b2b = lines == 4;
        let b2b_bonus = if qualifies_b2b && self.back_to_back_active {
            200
        } else {
            0
        };
        self.back_to_back_active = qualifies_b2b;

        let gained = base + combo_bonus + b2b_bonus;
        self.score += gained;
        gained
    }

    pub fn should_lock_now(grounded_since: Instant, lock_delay: Duration) -> bool {
        grounded_since.elapsed() >= lock_delay
    }

    pub fn line_flash_duration() -> Duration {
        Duration::from_millis(120)
    }

    fn refill_bag_if_needed(&mut self) {
        engine::refill_bag_if_needed(&mut self.shape_bag);
    }

    fn refill_preview_queue(&mut self) {
        while self.next_queue.len() <= PREVIEW_QUEUE_SIZE {
            self.refill_bag_if_needed();
            let shape = self
                .shape_bag
                .pop()
                .expect("shape bag should never be empty after refill");
            self.next_queue.push_back(shape);
        }
    }

    fn spawn_piece_from_shape(&mut self, shape: TetrominoShape) -> bool {
        let new_active_piece = ActivePiece {
            pos: SPAWN_POS,
            tetromino: Tetromino::new(shape, TetrominoRotation::Zero),
        };

        if self
            .game_board
            .is_valid_position(new_active_piece.pos, new_active_piece.tetromino)
        {
            self.game_board.active_piece = Some(new_active_piece);
            true
        } else {
            self.game_board.active_piece = None;
            self.phase = SessionPhase::GameOver;
            self.status_text =
                String::from("Game over: spawn blocked\nPress Enter or r to restart");
            false
        }
    }

    fn spawn_piece(&mut self) {
        let shape = self.next_shape();
        if self.spawn_piece_from_shape(shape) {
            self.hold_used_this_turn = false;
            self.grounded_since = None;
        }
    }

    fn is_active_piece_grounded(&self) -> bool {
        let Some(active_piece) = self.game_board.active_piece else {
            return false;
        };
        let candidate = Vec2::new(active_piece.pos.x, active_piece.pos.y + 1);
        !self
            .game_board
            .is_valid_position(candidate, active_piece.tetromino)
    }

    fn refresh_grounded_since(&mut self) {
        if self.game_board.active_piece.is_none() {
            self.grounded_since = None;
            return;
        }
        if self.is_active_piece_grounded() {
            if self.grounded_since.is_none() {
                self.grounded_since = Some(Instant::now());
            }
        } else {
            self.grounded_since = None;
        }
    }

    fn try_offset_position(pos: Vec2<isize>, dx: isize, dy: isize) -> Option<Vec2<isize>> {
        Some(Vec2::new(pos.x + dx, pos.y + dy))
    }

    fn rotation_direction_name(direction: MoveDirection) -> &'static str {
        match direction {
            MoveDirection::CW => "CW",
            MoveDirection::CCW => "CCW",
            _ => "-",
        }
    }
}
