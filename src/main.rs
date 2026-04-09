use crossterm::terminal;

use std::io::Result;
use std::collections::VecDeque;

use ratatui::prelude as tui;
use ratatui::widgets;

use itertools::Itertools;

mod utils;
use utils::Vec2;

mod tetromino;
use tetromino::Colors;
use tetromino::MoveDirection;
use tetromino::Tetromino;
use tetromino::TetrominoRotation;
use tetromino::TetrominoShape;

mod space_partition;

type Terminal = tui::Terminal<tui::CrosstermBackend<std::io::Stdout>>;

// fn gen_2d_range(from: usize, to: usize) -> impl Iterator<Item = (usize, usize)> {
//     (from..to).flat_map(move |a| (from..to).map(move |b| (a, b)))
// }

const TILE_SIZE: Vec2<usize> = Vec2 { x: 3, y: 2 };
const TILE_CHARS: [[char; TILE_SIZE.x]; TILE_SIZE.y] = [['┌', '─', '┐'], ['└', '─', '┘']];
const TILE_SYMBOLS: [[&str; TILE_SIZE.x]; TILE_SIZE.y] = [["┌", "─", "┐"], ["└", "─", "┘"]];
// const TILE_CHARS: [[char; TILE_SIZE.x]; TILE_SIZE.y] = [['▛', '▀', '▜'], ['▙', '▅', '▟']];
// const TILE_CHARS: [[char; TILE_SIZE.x]; TILE_SIZE.y] = [['▉', '▉', '▉'], ['▉', '▉', '▉']];

const GAME_SIZE: Vec2<usize> = Vec2 { x: 10, y: 22 };
const PREVIEW_QUEUE_SIZE: usize = 5;
const SPAWN_POS: Vec2<isize> = Vec2 { x: 3, y: 0 };
const QUEUE_BOARD_WIDTH: usize = 4;
const QUEUE_SLOT_HEIGHT: usize = 3;
const QUEUE_ITEM_COUNT: usize = PREVIEW_QUEUE_SIZE + 1;
const QUEUE_BOARD_HEIGHT: usize = QUEUE_SLOT_HEIGHT * QUEUE_ITEM_COUNT;

#[derive(Clone, Copy)]
struct ActivePiece {
    pos: Vec2<isize>,
    tetromino: Tetromino,
}

#[derive(Clone, Copy)]
struct GameBoard {
    grid: [[Option<Colors>; GAME_SIZE.x]; GAME_SIZE.y],
    grid_dims_chars: Vec2<usize>,
    active_peice: Option<ActivePiece>,
    flash_rows: [bool; GAME_SIZE.y],
}
impl GameBoard {
    fn new() -> Self {
        Self {
            grid: [[None; GAME_SIZE.x]; GAME_SIZE.y],
            grid_dims_chars: Vec2::<usize>::new(
                TILE_SIZE.x * GAME_SIZE.x,
                TILE_SIZE.y * GAME_SIZE.y,
            ),
            active_peice: None,
            flash_rows: [false; GAME_SIZE.y],
        }
    }
    fn grid_tile_buf_iterator(
        &self,
        area: tui::Rect,
    ) -> impl Iterator<Item = ((usize, usize), (usize, usize), (usize, usize), (u16, u16))> + '_
    {
        (0..self.grid_dims_chars.y).flat_map(move |char_y| {
            (0..self.grid_dims_chars.x).map(move |char_x| {
                (
                    (char_y / TILE_SIZE.y, char_x / TILE_SIZE.x),
                    (char_y, char_x),
                    (char_y % TILE_SIZE.y, char_x % TILE_SIZE.x),
                    (area.top() + char_y as u16, area.left() + char_x as u16),
                )
            })
        })
    }
    fn draw_to_board(&mut self, pos: Vec2<isize>, tetromino: Tetromino) {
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

    fn is_valid_position(&self, pos: Vec2<isize>, tetromino: Tetromino) -> bool {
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

    fn clear_full_lines(&mut self) -> usize {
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

    fn full_rows(&self) -> Vec<usize> {
        (0..GAME_SIZE.y)
            .filter(|row| self.grid[*row].iter().all(|cell| cell.is_some()))
            .collect()
    }

    fn set_flash_rows(&mut self, rows: &[usize]) {
        self.flash_rows = [false; GAME_SIZE.y];
        for row in rows {
            if *row < GAME_SIZE.y {
                self.flash_rows[*row] = true;
            }
        }
    }

    fn clear_flash_rows(&mut self) {
        self.flash_rows = [false; GAME_SIZE.y];
    }

    fn ghost_position(&self, ap: ActivePiece) -> Vec2<isize> {
        let mut ghost_pos = ap.pos;
        loop {
            let candidate = Vec2::new(ghost_pos.x, ghost_pos.y + 1);
            if self.is_valid_position(candidate, ap.tetromino) {
                ghost_pos = candidate;
            } else {
                break;
            }
        }
        ghost_pos
    }
}

#[derive(Clone, Copy)]
struct QueueBoard {
    grid: [[Option<Colors>; QUEUE_BOARD_WIDTH]; QUEUE_BOARD_HEIGHT],
    grid_dims_chars: Vec2<usize>,
}

impl QueueBoard {
    fn new() -> Self {
        Self {
            grid: [[None; QUEUE_BOARD_WIDTH]; QUEUE_BOARD_HEIGHT],
            grid_dims_chars: Vec2::new(
                TILE_SIZE.x * QUEUE_BOARD_WIDTH,
                TILE_SIZE.y * QUEUE_BOARD_HEIGHT,
            ),
        }
    }

    fn draw_piece_in_slot(&mut self, slot_idx: usize, shape: TetrominoShape) {
        let tetromino = Tetromino::new(shape, TetrominoRotation::Zero);
        let piece_width = tetromino
            .blocks
            .iter()
            .map(|(_, x)| *x)
            .max()
            .map(|x| x + 1)
            .unwrap_or(0);
        let x_offset = QUEUE_BOARD_WIDTH.saturating_sub(piece_width) / 2;
        let y_offset = slot_idx * QUEUE_SLOT_HEIGHT;

        for (piece_y, piece_x) in tetromino.blocks {
            let grid_y = y_offset + piece_y;
            let grid_x = x_offset + piece_x;
            if grid_y < QUEUE_BOARD_HEIGHT && grid_x < QUEUE_BOARD_WIDTH {
                self.grid[grid_y][grid_x] = Some(tetromino.color);
            }
        }
    }
}

impl widgets::Widget for QueueBoard {
    fn render(self, area: tui::Rect, buf: &mut tui::Buffer) {
        for char_y in 0..self.grid_dims_chars.y {
            for char_x in 0..self.grid_dims_chars.x {
                let grid_y = char_y / TILE_SIZE.y;
                let grid_x = char_x / TILE_SIZE.x;
                let tile_y = char_y % TILE_SIZE.y;
                let tile_x = char_x % TILE_SIZE.x;
                let buf_y = area.top() + char_y as u16;
                let buf_x = area.left() + char_x as u16;

                if let Some(monomino) = self.grid[grid_y][grid_x] {
                    buf.get_mut(buf_x, buf_y)
                        .set_symbol(TILE_SYMBOLS[tile_y][tile_x])
                        .set_fg(monomino.to_tui_color());
                }
            }
        }
    }
}

impl<'a> widgets::Widget for GameBoard {
    fn render(self, area: tui::Rect, buf: &mut tui::Buffer) {
        for ((grid_y, grid_x), (char_y, char_x), (tile_y, tile_x), (buf_y, buf_x)) in
            self.grid_tile_buf_iterator(area)
        {
            match self.grid[grid_y][grid_x] {
                Some(monomino) => {
                    let color = if self.flash_rows[grid_y] {
                        tui::Color::White
                    } else {
                        monomino.to_tui_color()
                    };
                    buf.get_mut(buf_x, buf_y)
                        .set_symbol(TILE_SYMBOLS[tile_y][tile_x])
                        .set_fg(color);
                }
                None => {}
            };
        }
        if let Some(ap) = self.active_peice {
            let ghost_pos = self.ghost_position(ap);
            if ghost_pos != ap.pos {
                for (grid_y, grid_x) in ap.tetromino.blocks.iter() {
                    for (tile_y, tile_x) in (0..TILE_SIZE.y).cartesian_product(0..TILE_SIZE.x) {
                        let Some(pos_on_grid_y) = grid_y.checked_add_signed(ghost_pos.y) else {
                            continue;
                        };
                        let Some(pos_on_grid_x) = grid_x.checked_add_signed(ghost_pos.x) else {
                            continue;
                        };
                        let (char_y, char_x) =
                            (pos_on_grid_y * TILE_SIZE.y, pos_on_grid_x * TILE_SIZE.x);
                        let (buf_y, buf_x) = (
                            area.top() + (char_y + tile_y) as u16,
                            area.left() + (char_x + tile_x) as u16,
                        );
                        buf.get_mut(buf_x, buf_y)
                            .set_symbol(TILE_SYMBOLS[tile_y][tile_x])
                            .set_fg(tui::Color::DarkGray);
                    }
                }
            }
        }
        if let Some(ap) = self.active_peice {
            for (grid_y, grid_x) in ap.tetromino.blocks.iter() {
                for (tile_y, tile_x) in (0..TILE_SIZE.y).cartesian_product(0..TILE_SIZE.x) {
                    let Some(pos_on_grid_y) = grid_y.checked_add_signed(ap.pos.y) else {
                        continue;
                    };
                    let Some(pos_on_grid_x) = grid_x.checked_add_signed(ap.pos.x) else {
                        continue;
                    };
                    let (char_y, char_x) =
                        (pos_on_grid_y * TILE_SIZE.y, pos_on_grid_x * TILE_SIZE.x);
                    let (buf_y, buf_x) = (
                        area.top() + (char_y + tile_y) as u16,
                        area.left() + (char_x + tile_x) as u16,
                    );

                    buf.get_mut(buf_x, buf_y)
                        .set_symbol(TILE_SYMBOLS[tile_y][tile_x])
                        .set_fg(ap.tetromino.color.to_tui_color());
                }
            }
        }
    }
}

enum Action {
    Quit,
    StartOrRestart,
    DebugDrawCurrentPiece,
    MovePiece(MoveDirection),
    HoldPiece,
    ToggleKickDebug,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AppPhase {
    Start,
    Playing,
    GameOver,
}

struct App {
    game_board: GameBoard,
    should_quit: bool,
    phase: AppPhase,
    debug_text: String,
    score: u32,
    lines_cleared: u32,
    combo_streak: i32,
    back_to_back_active: bool,
    shape_bag: Vec<TetrominoShape>,
    next_queue: VecDeque<TetrominoShape>,
    held_shape: Option<TetrominoShape>,
    hold_used_this_turn: bool,
    grounded_since: Option<std::time::Instant>,
    show_kick_debug: bool,
    last_kick_debug: String,
    line_flash_started: Option<std::time::Instant>,
}

impl App {
    fn new() -> App {
        App {
            game_board: GameBoard::new(),
            should_quit: false,
            phase: AppPhase::Start,
            debug_text: String::from("Press Enter to start"),
            score: 0,
            lines_cleared: 0,
            combo_streak: -1,
            back_to_back_active: false,
            shape_bag: Vec::new(),
            next_queue: VecDeque::new(),
            held_shape: None,
            hold_used_this_turn: false,
            grounded_since: None,
            show_kick_debug: false,
            last_kick_debug: String::from("No kick attempts yet"),
            line_flash_started: None,
        }
    }

    fn get_user_input(&self) -> Result<Option<Action>> {
        use crossterm::event as c_event;

        let timeout = std::time::Duration::from_millis(100);
        if c_event::poll(timeout)? {
            if let c_event::Event::Key(key) = c_event::read()? {
                if key.kind == c_event::KeyEventKind::Press {
                    return Ok(match key.code {
                        c_event::KeyCode::Char('q') => Some(Action::Quit),
                        c_event::KeyCode::Enter => Some(Action::StartOrRestart),
                        c_event::KeyCode::Char('r') => Some(Action::StartOrRestart),
                        c_event::KeyCode::Char('d') => Some(Action::DebugDrawCurrentPiece),
                        c_event::KeyCode::Char('h') => Some(Action::MovePiece(MoveDirection::Left)),
                        c_event::KeyCode::Char('j') => Some(Action::MovePiece(MoveDirection::Down)),
                        c_event::KeyCode::Char('l') => {
                            Some(Action::MovePiece(MoveDirection::Right))
                        }
                        c_event::KeyCode::Char('H') => Some(Action::MovePiece(MoveDirection::CCW)),
                        c_event::KeyCode::Char('L') => Some(Action::MovePiece(MoveDirection::CW)),
                        c_event::KeyCode::Char(' ') => {
                            Some(Action::MovePiece(MoveDirection::FirmDrop))
                        }
                        c_event::KeyCode::Char('c') => Some(Action::HoldPiece),
                        c_event::KeyCode::Char('k') => Some(Action::ToggleKickDebug),
                        _ => None,
                    });
                }
            }
        }
        Ok(None) // Return Ok(None) if no event is detected or if the event is not a key press
    }

    fn refill_bag_if_needed(&mut self) {
        if self.shape_bag.is_empty() {
            self.shape_bag = TetrominoShape::shuffled_bag().to_vec();
        }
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

    fn next_shape(&mut self) -> TetrominoShape {
        self.refill_preview_queue();
        let shape = self
            .next_queue
            .pop_front()
            .expect("preview queue should contain at least one shape");
        self.refill_preview_queue();
        shape
    }

    fn spawn_piece_from_shape(&mut self, shape: TetrominoShape) -> bool {
        let new_ap = ActivePiece {
            pos: SPAWN_POS,
            tetromino: Tetromino::new(shape, TetrominoRotation::Zero),
        };

        if self
            .game_board
            .is_valid_position(new_ap.pos, new_ap.tetromino)
        {
            self.game_board.active_peice = Some(new_ap);
            true
        } else {
            self.game_board.active_peice = None;
            self.phase = AppPhase::GameOver;
            self.debug_text = String::from("Game over: spawn blocked\nPress Enter or r to restart");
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

    fn reset_run(&mut self) {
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
        self.last_kick_debug = String::from("No kick attempts yet");
        self.line_flash_started = None;
        self.debug_text = String::from("Run started");
        self.phase = AppPhase::Playing;
        self.spawn_piece();
    }

    fn lock_active_piece_and_spawn(&mut self) {
        if let Some(ap) = self.game_board.active_peice {
            self.game_board.draw_to_board(ap.pos, ap.tetromino);
            self.game_board.active_peice = None;
            let full_rows = self.game_board.full_rows();
            if full_rows.is_empty() {
                self.apply_line_clear_outcome(0);
                self.spawn_piece();
            } else {
                self.game_board.set_flash_rows(&full_rows);
                self.line_flash_started = Some(std::time::Instant::now());
            }
        }
    }

    fn hold_active_piece(&mut self) -> bool {
        if self.hold_used_this_turn {
            return false;
        }
        let Some(ap) = self.game_board.active_peice else {
            return false;
        };

        let current_shape = ap.tetromino.shape;
        let replacement_shape = if let Some(held) = self.held_shape {
            held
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

    fn try_move_active_piece(&mut self, dx: isize, dy: isize) -> bool {
        let Some(ap) = self.game_board.active_peice else {
            return false;
        };

        let new_pos = Vec2::new(ap.pos.x + dx, ap.pos.y + dy);
        if self.game_board.is_valid_position(new_pos, ap.tetromino) {
            self.game_board.active_peice = Some(ActivePiece {
                pos: new_pos,
                tetromino: ap.tetromino,
            });
            true
        } else {
            false
        }
    }

    fn firm_drop_distance(&self) -> usize {
        let Some(ap) = self.game_board.active_peice else {
            return 0;
        };
        let ghost_pos = self.game_board.ghost_position(ap);
        (ghost_pos.y - ap.pos.y).max(0) as usize
    }

    fn apply_firm_drop(&mut self) -> usize {
        let Some(ap) = self.game_board.active_peice else {
            return 0;
        };
        let ghost_pos = self.game_board.ghost_position(ap);
        let dropped_cells = (ghost_pos.y - ap.pos.y).max(0) as usize;
        self.game_board.active_peice = Some(ActivePiece {
            pos: ghost_pos,
            tetromino: ap.tetromino,
        });
        dropped_cells
    }

    fn try_offset_position(pos: Vec2<isize>, dx: isize, dy: isize) -> Option<Vec2<isize>> {
        Some(Vec2::new(pos.x + dx, pos.y + dy))
    }

    fn is_active_piece_grounded(&self) -> bool {
        let Some(ap) = self.game_board.active_peice else {
            return false;
        };
        let candidate = Vec2::new(ap.pos.x, ap.pos.y + 1);
        !self
            .game_board
            .is_valid_position(candidate, ap.tetromino)
    }

    fn lock_delay_duration() -> std::time::Duration {
        std::time::Duration::from_millis(500)
    }

    fn refresh_grounded_since(&mut self) {
        if self.game_board.active_peice.is_none() {
            self.grounded_since = None;
            return;
        }
        if self.is_active_piece_grounded() {
            if self.grounded_since.is_none() {
                self.grounded_since = Some(std::time::Instant::now());
            }
        } else {
            self.grounded_since = None;
        }
    }

    fn should_lock_now(
        grounded_since: std::time::Instant,
        lock_delay: std::time::Duration,
    ) -> bool {
        grounded_since.elapsed() >= lock_delay
    }

    fn line_flash_duration() -> std::time::Duration {
        std::time::Duration::from_millis(120)
    }

    fn try_rotate_active_piece(&mut self, direction: MoveDirection) -> bool {
        let Some(ap) = self.game_board.active_peice else {
            return false;
        };

        let new_tetromino = ap.tetromino.rotate(direction);
        let from = ap.tetromino.rotation;
        let to = new_tetromino.rotation;
        let kicks = ap.tetromino.srs_kicks(direction);
        let mut attempts: Vec<String> = Vec::new();
        for (dx, dy) in kicks {
            let Some(candidate_pos) = App::try_offset_position(ap.pos, *dx, *dy) else {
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
                self.game_board.active_peice = Some(ActivePiece {
                    pos: candidate_pos,
                    tetromino: new_tetromino,
                });
                self.last_kick_debug = format!(
                    "Kick {} {:?}->{:?}: success\n{}",
                    App::rotation_direction_name(direction),
                    from,
                    to,
                    attempts.join("\n")
                );
                return true;
            }
        }
        self.last_kick_debug = format!(
            "Kick {} {:?}->{:?}: failed\n{}",
            App::rotation_direction_name(direction),
            from,
            to,
            attempts.join("\n")
        );
        false
    }

    // Logic for making the current piece static and making a new one
    // {
    //     if let Some(ap) = self.game_board.active_peice {
    //         self.game_board.draw_to_board(ap.pos, ap.tetromino);
    //         let new_ap = ActivePiece {
    //             pos: Vec2::new(3, 0),
    //             tetromino: TetrominoShape::get_data(
    //                 TetrominoShape::O,
    //                 TetrominoRotation::Zero,
    //             ),
    //         };
    //         self.game_board.active_peice = Some(new_ap);
    //     }
    // }

    fn game_loop(&mut self, mut terminal: Terminal) -> Result<()> {
        let input_rate = std::time::Duration::from_millis(100);
        let loop_rate = std::time::Duration::from_millis(10); // consistent loop rate

        let mut last_input_check = std::time::Instant::now();
        let mut last_gravity_frame_update = std::time::Instant::now();
        let mut needs_redraw = true; // flag to track if we need to redraw

        loop {
            let loop_start = std::time::Instant::now();
            // Input handling
            if last_input_check.elapsed() >= input_rate {
                if let Some(action) = self.get_user_input()? {
                    match action {
                        Action::Quit => self.should_quit = true,
                        Action::StartOrRestart => {
                            self.reset_run();
                            needs_redraw = true;
                        }
                        Action::DebugDrawCurrentPiece => {
                            if self.phase == AppPhase::Playing {
                                self.lock_active_piece_and_spawn();
                                needs_redraw = true;
                            }
                        }
                        Action::HoldPiece => {
                            if self.phase == AppPhase::Playing {
                                self.hold_active_piece();
                                needs_redraw = true;
                            }
                        }
                        Action::ToggleKickDebug => {
                            self.show_kick_debug = !self.show_kick_debug;
                            needs_redraw = true;
                        }
                        Action::MovePiece(direction) => {
                            if self.phase != AppPhase::Playing {
                                continue;
                            }
                            match direction {
                                MoveDirection::Left => {
                                    if self.try_move_active_piece(-1, 0) {
                                        self.grounded_since = None;
                                        self.refresh_grounded_since();
                                    }
                                }
                                MoveDirection::Right => {
                                    if self.try_move_active_piece(1, 0) {
                                        self.grounded_since = None;
                                        self.refresh_grounded_since();
                                    }
                                }
                                MoveDirection::Down => {
                                    last_gravity_frame_update = std::time::Instant::now();
                                    if self.try_move_active_piece(0, 1) {
                                        self.score += App::score_for_soft_drop_cells(1);
                                        self.grounded_since = None;
                                        self.refresh_grounded_since();
                                    } else {
                                        self.refresh_grounded_since();
                                    }
                                }
                                MoveDirection::CCW => {
                                    if self.try_rotate_active_piece(MoveDirection::CCW) {
                                        self.grounded_since = None;
                                        self.refresh_grounded_since();
                                    }
                                }
                                MoveDirection::CW => {
                                    if self.try_rotate_active_piece(MoveDirection::CW) {
                                        self.grounded_since = None;
                                        self.refresh_grounded_since();
                                    }
                                }
                                MoveDirection::FirmDrop => {
                                    let dropped_cells = self.apply_firm_drop();
                                    self.score += App::score_for_firm_drop_cells(dropped_cells);
                                    if self.game_board.active_peice.is_some() {
                                        self.lock_active_piece_and_spawn();
                                        self.grounded_since = None;
                                    }
                                }
                            }
                            needs_redraw = true;
                        }
                    };
                    last_input_check = std::time::Instant::now();
                }
            }

            // If a move action occured, recompute ghost block

            if let Some(start) = self.line_flash_started {
                if start.elapsed() >= App::line_flash_duration() {
                    let cleared = self.game_board.clear_full_lines();
                    self.game_board.clear_flash_rows();
                    self.line_flash_started = None;
                    let gained = self.apply_line_clear_outcome(cleared);
                    self.debug_text = format!(
                        "Cleared {cleared} line(s) (+{gained})\nScore: {}\nLines: {}\nCombo: {}\nB2B: {}",
                        self.score,
                        self.lines_cleared,
                        self.combo_display(),
                        if self.back_to_back_active { "on" } else { "off" }
                    );
                    self.spawn_piece();
                    needs_redraw = true;
                }
            }

            // Gravity handling
            if self.phase == AppPhase::Playing
                && last_gravity_frame_update.elapsed() >= self.gravity_frame_rate()
            {
                if self.game_board.active_peice.is_some() {
                    if self.try_move_active_piece(0, 1) {
                        self.grounded_since = None;
                    } else {
                        self.refresh_grounded_since();
                        if let Some(grounded_since) = self.grounded_since {
                            if App::should_lock_now(grounded_since, App::lock_delay_duration()) {
                                self.lock_active_piece_and_spawn();
                                self.grounded_since = None;
                            }
                        }
                    }
                }

                last_gravity_frame_update = std::time::Instant::now();
                needs_redraw = true;
            }

            // Redraw frame if needed
            if needs_redraw {
                terminal.draw(|frame: &mut tui::Frame<'_>| self.make_frame(frame))?;
                needs_redraw = false; // reset flag after redrawing
            }

            // Check for quit condition
            if self.should_quit {
                break;
            }

            let time_now = std::time::Instant::now();
            let loop_duration_already_served = time_now.duration_since(loop_start);
            if let Some(sleep_time) = loop_rate.checked_sub(loop_duration_already_served) {
                std::thread::sleep(sleep_time);
            }
        }
        Ok(())
    }

    fn make_frame(&self, frame: &mut tui::Frame) {
        const MIN_SIZE: Vec2<u16> = Vec2 { x: 60, y: 48 };

        let frame_area = frame.size();

        if frame_area.height < MIN_SIZE.y || frame_area.width < MIN_SIZE.x {
            let size_warning = format!(
                "Required Terminal Size is {}x{}\nYour Terminal Size is {}x{}",
                MIN_SIZE.x, MIN_SIZE.y, frame_area.width, frame_area.height
            );
            frame.render_widget(
                widgets::Paragraph::new(size_warning).block(
                    widgets::Block::default()
                        .title("Error")
                        .borders(widgets::Borders::ALL),
                ),
                frame_area,
            );
            // TODO figure out how to get the app to not continue from here
            return;
        }

        let top_level_layout = tui::Layout::default()
            .direction(tui::Direction::Vertical)
            .constraints([
                tui::Constraint::Length(self.game_board.grid_dims_chars.y as u16),
                tui::Constraint::Min(10),
            ])
            .split(frame_area);

        let debug_layout = top_level_layout[1];
        let game_layout = top_level_layout[0];

        let wing_width = (game_layout.width - self.game_board.grid_dims_chars.x as u16) / 2;

        let game_layout = tui::Layout::default()
            .direction(tui::Direction::Horizontal)
            .constraints([
                tui::Constraint::Length(wing_width),
                tui::Constraint::Length(self.game_board.grid_dims_chars.x as u16),
                tui::Constraint::Length(wing_width),
            ])
            .split(top_level_layout[0]);

        let left = game_layout[0];
        let board_layout = game_layout[1];
        let right = game_layout[2];

        let queue_area_height = (QUEUE_BOARD_HEIGHT * TILE_SIZE.y + 2) as u16;
        let left_sections = tui::Layout::default()
            .direction(tui::Direction::Vertical)
            .constraints([tui::Constraint::Length(queue_area_height), tui::Constraint::Min(0)])
            .split(left);

        let debug_contents = if self.show_kick_debug {
            format!("{}\n\n-- Kick Debug --\n{}", self.debug_text, self.last_kick_debug)
        } else {
            self.debug_text.clone()
        };
        frame.render_widget(
            widgets::Paragraph::new(debug_contents).block(
                widgets::Block::default()
                    .title("debug")
                    .borders(widgets::Borders::ALL),
            ),
            debug_layout,
        );

        let queue_block = widgets::Block::default()
            .title("queue (hold + next)")
            .borders(widgets::Borders::ALL);
        let queue_inner = queue_block.inner(left_sections[0]);
        frame.render_widget(queue_block, left_sections[0]);
        frame.render_widget(self.queue_board_widget(), queue_inner);
        frame.render_widget(
            widgets::Paragraph::new(format!(
                "Score: {}\nLines: {}\nLevel: {}\nCombo: {}\nB2B: {}",
                self.score,
                self.lines_cleared,
                self.current_level(),
                self.combo_display(),
                if self.back_to_back_active { "on" } else { "off" }
            ))
            .block(
                widgets::Block::default()
                    .title("stats")
                    .borders(widgets::Borders::ALL),
            ),
            left_sections[1],
        );
        frame.render_widget(
            widgets::Paragraph::new(
                "q: quit\nd: lock+spawn\nh/j/l: left/down/right\nH/L: rotate ccw/cw\nSpace: firm drop\nc: hold piece\nk: toggle kick debug",
            )
            .block(
                widgets::Block::default()
                    .title("controls")
                    .borders(widgets::Borders::ALL),
            ),
            right,
        );
        frame.render_widget(self.game_board, board_layout);

        if self.phase == AppPhase::Start || self.phase == AppPhase::GameOver {
            let (title, body) = if self.phase == AppPhase::Start {
                (
                    "Tetris",
                    "Press Enter or r to start\nq quits\n\nControls: h/j/l, H/L, c, Space",
                )
            } else {
                (
                    "Game Over",
                    "Press Enter or r to restart\nq quits\n\nNice run.",
                )
            };
            let popup = centered_rect(60, 35, frame_area);
            frame.render_widget(widgets::Clear, popup);
            frame.render_widget(
                widgets::Paragraph::new(body).block(
                    widgets::Block::default()
                        .title(title)
                        .borders(widgets::Borders::ALL),
                ),
                popup,
            );
        }
    }

    fn queue_board_widget(&self) -> QueueBoard {
        let mut queue_board = QueueBoard::new();
        if let Some(shape) = self.held_shape {
            queue_board.draw_piece_in_slot(0, shape);
        }
        for (i, shape) in self.next_queue.iter().take(PREVIEW_QUEUE_SIZE).enumerate() {
            queue_board.draw_piece_in_slot(i + 1, *shape);
        }
        queue_board
    }

    fn score_for_line_clear_count(lines: usize) -> u32 {
        match lines {
            1 => 100,
            2 => 300,
            3 => 500,
            4 => 800,
            _ => 0,
        }
    }

    fn combo_display(&self) -> u32 {
        self.combo_streak.max(0) as u32
    }

    fn apply_line_clear_outcome(&mut self, lines: usize) -> u32 {
        if lines == 0 {
            self.combo_streak = -1;
            return 0;
        }

        self.lines_cleared += lines as u32;
        self.combo_streak += 1;

        let base = App::score_for_line_clear_count(lines);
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

    fn score_for_soft_drop_cells(cells: usize) -> u32 {
        cells as u32
    }

    fn score_for_firm_drop_cells(cells: usize) -> u32 {
        (cells as u32) * 2
    }

    fn current_level(&self) -> u32 {
        App::level_for_lines(self.lines_cleared)
    }

    fn level_for_lines(lines: u32) -> u32 {
        (lines / 10) + 1
    }

    fn gravity_frame_rate_for_level(level: u32) -> std::time::Duration {
        let level_index = level.saturating_sub(1);
        let ms = 1000u64.saturating_sub((level_index as u64) * 75).max(100);
        std::time::Duration::from_millis(ms)
    }

    fn gravity_frame_rate(&self) -> std::time::Duration {
        App::gravity_frame_rate_for_level(self.current_level())
    }

    fn rotation_direction_name(direction: MoveDirection) -> &'static str {
        match direction {
            MoveDirection::CW => "CW",
            MoveDirection::CCW => "CCW",
            _ => "-",
        }
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, r: tui::Rect) -> tui::Rect {
    let popup_layout = tui::Layout::default()
        .direction(tui::Direction::Vertical)
        .constraints([
            tui::Constraint::Percentage((100 - percent_y) / 2),
            tui::Constraint::Percentage(percent_y),
            tui::Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    tui::Layout::default()
        .direction(tui::Direction::Horizontal)
        .constraints([
            tui::Constraint::Percentage((100 - percent_x) / 2),
            tui::Constraint::Percentage(percent_x),
            tui::Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

fn initialize_panic_handler() {
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        crossterm::execute!(std::io::stderr(), terminal::LeaveAlternateScreen).unwrap();
        terminal::disable_raw_mode().unwrap();
        original_hook(panic_info);
    }));
}

fn main() -> Result<()> {
    initialize_panic_handler();

    terminal::enable_raw_mode()?;
    crossterm::execute!(std::io::stderr(), terminal::EnterAlternateScreen)?;

    let mut terminal = tui::Terminal::new(tui::CrosstermBackend::new(std::io::stdout()))?;
    terminal.clear()?;

    let mut app = App::new();

    // let mut t = TetrominoShape::get_data(TetrominoShape::L, TetrominoRotation::Zero);
    // t.move_down(5);

    app.spawn_piece();

    let status = app.game_loop(terminal);

    crossterm::execute!(std::io::stderr(), terminal::LeaveAlternateScreen)?;
    terminal::disable_raw_mode()?;

    status?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_i_piece_can_reach_left_wall() {
        let mut app = App::new();
        app.game_board.active_peice = Some(ActivePiece {
            pos: Vec2::new(3isize, 0isize),
            tetromino: Tetromino::new(TetrominoShape::I, TetrominoRotation::Ninety),
        });

        while app.try_move_active_piece(-1, 0) {}

        let ap = app.game_board.active_peice.expect("piece should exist");
        let leftmost_x = ap
            .tetromino
            .blocks
            .iter()
            .filter_map(|(_, x)| x.checked_add_signed(ap.pos.x))
            .min()
            .expect("piece has blocks");
        assert_eq!(leftmost_x, 0);
    }

    #[test]
    fn first_seven_shapes_from_fresh_queue_are_unique() {
        let mut app = App::new();
        let mut seen = [false; 7];

        for _ in 0..7 {
            let shape = app.next_shape();
            let idx = match shape {
                TetrominoShape::T => 0,
                TetrominoShape::L => 1,
                TetrominoShape::J => 2,
                TetrominoShape::S => 3,
                TetrominoShape::Z => 4,
                TetrominoShape::I => 5,
                TetrominoShape::O => 6,
            };
            assert!(!seen[idx], "duplicate shape in first bag");
            seen[idx] = true;
        }
    }

    #[test]
    fn hold_is_restricted_to_once_per_active_piece() {
        let mut app = App::new();
        app.spawn_piece();
        let initial_shape = app
            .game_board
            .active_peice
            .expect("spawned piece should exist")
            .tetromino
            .shape;

        assert!(app.hold_active_piece());
        let first_after_hold = app
            .game_board
            .active_peice
            .expect("piece should exist after hold")
            .tetromino
            .shape;
        assert_ne!(initial_shape, first_after_hold);

        assert!(!app.hold_active_piece());
        let second_after_hold_attempt = app
            .game_board
            .active_peice
            .expect("piece should still exist")
            .tetromino
            .shape;
        assert_eq!(first_after_hold, second_after_hold_attempt);
    }

    #[test]
    fn clears_full_lines_and_compacts_rows() {
        let mut board = GameBoard::new();
        board.grid[GAME_SIZE.y - 1] = [Some(Colors::Blue); GAME_SIZE.x];
        board.grid[GAME_SIZE.y - 2][0] = Some(Colors::Red);

        let cleared = board.clear_full_lines();

        assert_eq!(cleared, 1);
        assert!(matches!(
            board.grid[GAME_SIZE.y - 1][0],
            Some(Colors::Red)
        ));
        assert!(board.grid[GAME_SIZE.y - 1][1].is_none());
    }

    #[test]
    fn line_clear_scoring_table_matches_expected_values() {
        assert_eq!(App::score_for_line_clear_count(0), 0);
        assert_eq!(App::score_for_line_clear_count(1), 100);
        assert_eq!(App::score_for_line_clear_count(2), 300);
        assert_eq!(App::score_for_line_clear_count(3), 500);
        assert_eq!(App::score_for_line_clear_count(4), 800);
    }

    #[test]
    fn drop_scoring_tables_match_expected_values() {
        assert_eq!(App::score_for_soft_drop_cells(0), 0);
        assert_eq!(App::score_for_soft_drop_cells(3), 3);
        assert_eq!(App::score_for_firm_drop_cells(0), 0);
        assert_eq!(App::score_for_firm_drop_cells(3), 6);
    }

    #[test]
    fn combo_and_b2b_tracking_progresses_correctly() {
        let mut app = App::new();

        let first_tetris = app.apply_line_clear_outcome(4);
        assert_eq!(first_tetris, 800);
        assert_eq!(app.combo_display(), 0);
        assert!(app.back_to_back_active);

        let second_tetris = app.apply_line_clear_outcome(4);
        assert_eq!(second_tetris, 800 + 50 + 200);
        assert_eq!(app.combo_display(), 1);
        assert!(app.back_to_back_active);

        let single = app.apply_line_clear_outcome(1);
        assert_eq!(single, 100 + 100);
        assert_eq!(app.combo_display(), 2);
        assert!(!app.back_to_back_active);

        let no_clear = app.apply_line_clear_outcome(0);
        assert_eq!(no_clear, 0);
        assert_eq!(app.combo_display(), 0);
    }

    #[test]
    fn level_progression_matches_lines_cleared() {
        assert_eq!(App::level_for_lines(0), 1);
        assert_eq!(App::level_for_lines(9), 1);
        assert_eq!(App::level_for_lines(10), 2);
        assert_eq!(App::level_for_lines(25), 3);
    }

    #[test]
    fn gravity_speed_scales_with_level_and_has_floor() {
        assert_eq!(
            App::gravity_frame_rate_for_level(1),
            std::time::Duration::from_millis(1000)
        );
        assert_eq!(
            App::gravity_frame_rate_for_level(2),
            std::time::Duration::from_millis(925)
        );
        assert_eq!(
            App::gravity_frame_rate_for_level(100),
            std::time::Duration::from_millis(100)
        );
    }

    #[test]
    fn lock_delay_has_expected_duration() {
        assert_eq!(App::lock_delay_duration(), std::time::Duration::from_millis(500));
    }

    #[test]
    fn lock_delay_threshold_check_works() {
        let now = std::time::Instant::now();
        let short = now - std::time::Duration::from_millis(100);
        let long = now - std::time::Duration::from_millis(700);
        assert!(!App::should_lock_now(short, App::lock_delay_duration()));
        assert!(App::should_lock_now(long, App::lock_delay_duration()));
    }

    #[test]
    fn ghost_piece_drops_to_floor_on_empty_board() {
        let board = GameBoard::new();
        let ap = ActivePiece {
            pos: Vec2::new(3, 0),
            tetromino: Tetromino::new(TetrominoShape::O, TetrominoRotation::Zero),
        };
        let ghost = board.ghost_position(ap);
        assert_eq!(ghost.y, (GAME_SIZE.y - 2) as isize);
        assert_eq!(ghost.x, 3);
    }

    #[test]
    fn ghost_piece_stops_above_stack() {
        let mut board = GameBoard::new();
        board.grid[10][3] = Some(Colors::Blue);

        let ap = ActivePiece {
            pos: Vec2::new(3, 0),
            tetromino: Tetromino::new(TetrominoShape::O, TetrominoRotation::Zero),
        };
        let ghost = board.ghost_position(ap);
        assert_eq!(ghost.y, 8);
        assert_eq!(ghost.x, 3);
    }

    #[test]
    fn full_rows_detection_finds_only_complete_rows() {
        let mut board = GameBoard::new();
        board.grid[0] = [Some(Colors::Blue); GAME_SIZE.x];
        board.grid[2][0] = Some(Colors::Red);
        board.grid[5] = [Some(Colors::Green); GAME_SIZE.x];

        let rows = board.full_rows();
        assert_eq!(rows, vec![0, 5]);
    }

    #[test]
    fn firm_drop_distance_matches_ghost_distance() {
        let mut app = App::new();
        app.game_board.active_peice = Some(ActivePiece {
            pos: Vec2::new(3, 0),
            tetromino: Tetromino::new(TetrominoShape::O, TetrominoRotation::Zero),
        });

        let distance = app.firm_drop_distance();
        assert_eq!(distance, GAME_SIZE.y - 2);
    }
}
