use crossterm::terminal;

use std::io::Result;

use ratatui::prelude as tui;
use ratatui::widgets;

use itertools::Itertools;

mod utils;
use utils::Vec2;

mod engine;
use engine::GameBoard;
use engine::GAME_SIZE;
use engine::PREVIEW_QUEUE_SIZE;

mod tetromino;
use tetromino::Colors;
use tetromino::MoveDirection;
use tetromino::Tetromino;
use tetromino::TetrominoRotation;
use tetromino::TetrominoShape;

mod session;
use session::GameSession;
use session::SessionPhase;

mod space_partition;

type Terminal = tui::Terminal<tui::CrosstermBackend<std::io::Stdout>>;

// fn gen_2d_range(from: usize, to: usize) -> impl Iterator<Item = (usize, usize)> {
//     (from..to).flat_map(move |a| (from..to).map(move |b| (a, b)))
// }

const TILE_SIZE: Vec2<usize> = Vec2 { x: 3, y: 2 };
const TILE_SYMBOLS: [[&str; TILE_SIZE.x]; TILE_SIZE.y] = [["┌", "─", "┐"], ["└", "─", "┘"]];
// const TILE_CHARS: [[char; TILE_SIZE.x]; TILE_SIZE.y] = [['▛', '▀', '▜'], ['▙', '▅', '▟']];
// const TILE_CHARS: [[char; TILE_SIZE.x]; TILE_SIZE.y] = [['▉', '▉', '▉'], ['▉', '▉', '▉']];
const PREVIEW_BOARD_WIDTH: usize = 4;
const PREVIEW_SLOT_HEIGHT: usize = 3;
const HOLD_ITEM_COUNT: usize = 1;
const QUEUE_ITEM_COUNT: usize = PREVIEW_QUEUE_SIZE;
const HOLD_BOARD_HEIGHT: usize = PREVIEW_SLOT_HEIGHT * HOLD_ITEM_COUNT;
const QUEUE_BOARD_HEIGHT: usize = PREVIEW_SLOT_HEIGHT * QUEUE_ITEM_COUNT;

#[derive(Clone, Copy)]
struct PreviewBoard<const HEIGHT: usize> {
    grid: [[Option<Colors>; PREVIEW_BOARD_WIDTH]; HEIGHT],
}

impl<const HEIGHT: usize> PreviewBoard<HEIGHT> {
    fn new() -> Self {
        Self {
            grid: [[None; PREVIEW_BOARD_WIDTH]; HEIGHT],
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
        let x_offset = PREVIEW_BOARD_WIDTH.saturating_sub(piece_width) / 2;
        let y_offset = slot_idx * PREVIEW_SLOT_HEIGHT;

        for (piece_y, piece_x) in tetromino.blocks {
            let grid_y = y_offset + piece_y;
            let grid_x = x_offset + piece_x;
            if grid_y < HEIGHT && grid_x < PREVIEW_BOARD_WIDTH {
                self.grid[grid_y][grid_x] = Some(tetromino.color);
            }
        }
    }
}

impl<const HEIGHT: usize> widgets::Widget for PreviewBoard<HEIGHT> {
    fn render(self, area: tui::Rect, buf: &mut tui::Buffer) {
        for char_y in 0..(TILE_SIZE.y * HEIGHT) {
            for char_x in 0..(TILE_SIZE.x * PREVIEW_BOARD_WIDTH) {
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
        for grid_y in 0..GAME_SIZE.y {
            for grid_x in 0..GAME_SIZE.x {
                let Some(monomino) = self.grid[grid_y][grid_x] else {
                    continue;
                };
                let color = if self.flash_rows[grid_y] {
                    tui::Color::White
                } else {
                    monomino.to_tui_color()
                };

                for (tile_y, tile_x) in (0..TILE_SIZE.y).cartesian_product(0..TILE_SIZE.x) {
                    let buf_y = area.top() + (grid_y * TILE_SIZE.y + tile_y) as u16;
                    let buf_x = area.left() + (grid_x * TILE_SIZE.x + tile_x) as u16;
                    buf.get_mut(buf_x, buf_y)
                        .set_symbol(TILE_SYMBOLS[tile_y][tile_x])
                        .set_fg(color);
                }
            }
        }
        if let Some(ap) = self.active_piece {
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
        if let Some(ap) = self.active_piece {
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

struct App {
    session: GameSession,
    should_quit: bool,
    show_kick_debug: bool,
    last_kick_debug: String,
    action_queue: std::collections::VecDeque<Action>,
}

impl App {
    fn new() -> App {
        App {
            session: GameSession::new(),
            should_quit: false,
            show_kick_debug: false,
            last_kick_debug: String::from("No kick attempts yet"),
            action_queue: std::collections::VecDeque::new(),
        }
    }

    fn map_key_to_action(key: crossterm::event::KeyCode) -> Option<Action> {
        use crossterm::event::KeyCode;

        match key {
            KeyCode::Char('q') => Some(Action::Quit),
            KeyCode::Enter => Some(Action::StartOrRestart),
            KeyCode::Char('r') => Some(Action::StartOrRestart),
            KeyCode::Char('d') => Some(Action::DebugDrawCurrentPiece),
            KeyCode::Char('h') => Some(Action::MovePiece(MoveDirection::Left)),
            KeyCode::Char('j') => Some(Action::MovePiece(MoveDirection::Down)),
            KeyCode::Char('l') => Some(Action::MovePiece(MoveDirection::Right)),
            KeyCode::Char('H') => Some(Action::MovePiece(MoveDirection::CCW)),
            KeyCode::Char('L') => Some(Action::MovePiece(MoveDirection::CW)),
            KeyCode::Char(' ') => Some(Action::MovePiece(MoveDirection::FirmDrop)),
            KeyCode::Char('c') => Some(Action::HoldPiece),
            KeyCode::Char('k') => Some(Action::ToggleKickDebug),
            _ => None,
        }
    }

    fn collect_input_events(&mut self) -> Result<usize> {
        use crossterm::event as c_event;

        let mut queued = 0;
        while c_event::poll(std::time::Duration::ZERO)? {
            if let c_event::Event::Key(key) = c_event::read()? {
                if key.kind == c_event::KeyEventKind::Press {
                    if let Some(action) = Self::map_key_to_action(key.code) {
                        self.action_queue.push_back(action);
                        queued += 1;
                    }
                }
            }
        }
        Ok(queued)
    }

    fn process_action_queue(&mut self, last_gravity_frame_update: &mut std::time::Instant) -> bool {
        let mut needs_redraw = false;

        while let Some(action) = self.action_queue.pop_front() {
            let applied = match action {
                Action::Quit => {
                    self.should_quit = true;
                    true
                }
                Action::StartOrRestart => {
                    self.session.reset_run();
                    true
                }
                Action::DebugDrawCurrentPiece => {
                    if self.session.phase() != SessionPhase::Playing {
                        false
                    } else {
                        self.session.lock_active_piece_and_spawn();
                        true
                    }
                }
                Action::HoldPiece => {
                    if self.session.phase() != SessionPhase::Playing {
                        false
                    } else {
                        self.session.hold_active_piece()
                    }
                }
                Action::ToggleKickDebug => {
                    self.show_kick_debug = !self.show_kick_debug;
                    true
                }
                Action::MovePiece(direction) => {
                    if self.session.phase() != SessionPhase::Playing {
                        false
                    } else {
                        match direction {
                            MoveDirection::Left => self.session.try_move_active_piece(-1, 0),
                            MoveDirection::Right => self.session.try_move_active_piece(1, 0),
                            MoveDirection::Down => {
                                let moved = self.session.soft_drop();
                                if moved {
                                    *last_gravity_frame_update = std::time::Instant::now();
                                }
                                moved
                            }
                            MoveDirection::CCW => {
                                let attempt =
                                    self.session.try_rotate_active_piece(MoveDirection::CCW);
                                if let Some(attempt) = attempt {
                                    let success = attempt.success;
                                    self.last_kick_debug = attempt.debug_text;
                                    success
                                } else {
                                    false
                                }
                            }
                            MoveDirection::CW => {
                                let attempt =
                                    self.session.try_rotate_active_piece(MoveDirection::CW);
                                if let Some(attempt) = attempt {
                                    let success = attempt.success;
                                    self.last_kick_debug = attempt.debug_text;
                                    success
                                } else {
                                    false
                                }
                            }
                            MoveDirection::FirmDrop => {
                                let had_active_piece = self.session.active_piece().is_some();
                                let dropped_cells = self.session.firm_drop_and_lock();
                                had_active_piece
                                    && (dropped_cells > 0
                                        || self.session.active_piece().is_some()
                                        || self.session.phase() != SessionPhase::Playing)
                            }
                        }
                    }
                }
            };

            if applied {
                needs_redraw = true;
                break;
            }
        }

        needs_redraw
    }

    fn game_loop(&mut self, mut terminal: Terminal) -> Result<()> {
        let loop_rate = std::time::Duration::from_millis(10); // consistent loop rate

        let mut last_gravity_frame_update = std::time::Instant::now();
        let mut needs_redraw = true; // flag to track if we need to redraw

        loop {
            let loop_start = std::time::Instant::now();
            // Input handling
            let queued_actions = self.collect_input_events()?;
            if queued_actions > 0 {
                if self.process_action_queue(&mut last_gravity_frame_update) {
                    needs_redraw = true;
                }
            }

            // If a move action occured, recompute ghost block
            if self.session.update_line_clear_animation() {
                needs_redraw = true;
            }

            // Gravity handling
            let should_step_gravity = self.session.phase() == SessionPhase::Playing
                && last_gravity_frame_update.elapsed() >= self.session.gravity_frame_rate();

            if should_step_gravity {
                self.session.step_gravity();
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
        let board_width_chars = (TILE_SIZE.x * GAME_SIZE.x) as u16;
        let side_panel_width = (TILE_SIZE.x * PREVIEW_BOARD_WIDTH + 2) as u16;
        let min_size = Vec2 {
            x: board_width_chars + side_panel_width * 2,
            y: 7 + (TILE_SIZE.y * GAME_SIZE.y) as u16 + 9,
        };

        let frame_area = frame.size();

        if frame_area.height < min_size.y || frame_area.width < min_size.x {
            let size_warning = format!(
                "Required Terminal Size is {}x{}\nYour Terminal Size is {}x{}",
                min_size.x, min_size.y, frame_area.width, frame_area.height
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
                tui::Constraint::Length(7),
                tui::Constraint::Length((TILE_SIZE.y * GAME_SIZE.y) as u16),
                tui::Constraint::Length(9),
            ])
            .split(frame_area);

        let title_layout = top_level_layout[0];
        let game_layout = top_level_layout[1];
        let debug_layout = top_level_layout[2];

        let gutter_width = game_layout
            .width
            .saturating_sub(board_width_chars + side_panel_width * 2)
            / 2;

        let game_layout = tui::Layout::default()
            .direction(tui::Direction::Horizontal)
            .constraints([
                tui::Constraint::Length(gutter_width),
                tui::Constraint::Length(side_panel_width),
                tui::Constraint::Length(board_width_chars),
                tui::Constraint::Length(side_panel_width),
                tui::Constraint::Length(gutter_width),
            ])
            .split(game_layout);

        let left_layout = game_layout[1];
        let board_layout = game_layout[2];
        let queue_layout = game_layout[3];

        let left_layout = tui::Layout::default()
            .direction(tui::Direction::Vertical)
            .constraints([
                tui::Constraint::Length((TILE_SIZE.y * HOLD_BOARD_HEIGHT + 2) as u16),
                tui::Constraint::Length(15),
            ])
            .split(left_layout);

        let hold_layout = left_layout[0];
        let controls_layout = left_layout[1];

        let title_contents = format!(
            r#" _____ _____ ___________ _____ _____ 
|_   _|  ___|_   _| ___ \_   _/  ___|
  | | | |__   | | | |_/ / | | \ `--. 
  | | |  __|  | | |    /  | |  `--. \
  | | | |___  | | | |\ \ _| |_/\__/ /
  \_/ \____/  \_/ \_| \_|\___/\____/ "#
        );
        // let title_layout = centered_rect((37 / title_layout.width * 100) as u16, 100, title_layout);
        frame.render_widget(
            widgets::Paragraph::new(title_contents)
                .alignment(tui::Alignment::Center)
                .block(widgets::Block::default()),
            title_layout,
        );

        let debug_contents = if self.show_kick_debug {
            format!(
                "{}\n\n-- Kick Debug --\n{}",
                self.session.status_text(),
                self.last_kick_debug
            )
        } else {
            self.session.status_text().to_string()
        };
        frame.render_widget(
            widgets::Paragraph::new(debug_contents).block(
                widgets::Block::default()
                    .title("debug")
                    .borders(widgets::Borders::ALL),
            ),
            debug_layout,
        );

        let hold_block = widgets::Block::default()
            .title("hold")
            .borders(widgets::Borders::ALL);
        let hold_inner = hold_block.inner(hold_layout);
        frame.render_widget(hold_block, hold_layout);
        frame.render_widget(self.hold_board_widget(), hold_inner);

        let queue_block = widgets::Block::default()
            .title("queue")
            .borders(widgets::Borders::ALL);
        let queue_inner = queue_block.inner(queue_layout);
        frame.render_widget(queue_block, queue_layout);
        frame.render_widget(self.queue_board_widget(), queue_inner);

        frame.render_widget(self.session.board(), board_layout);
        frame.render_widget(
            widgets::Paragraph::new(format!(
                "Score: {}\nLines: {}\nLevel: {}\nCombo: {}\nB2B: {}\n\nq: quit\nd: lock+spawn\nh/j/l: left/down/right\nH/L: rotate ccw/cw\nSpace: firm drop\nc: hold piece\nk: toggle kick debug",
                self.session.score(),
                self.session.lines_cleared(),
                self.session.current_level(),
                self.session.combo_display(),
                if self.session.back_to_back_active() {
                    "on"
                } else {
                    "off"
                }
            ))
            .block(
                widgets::Block::default()
                    .title("controls")
                    .borders(widgets::Borders::ALL),
            ),
            controls_layout,
        );

        if self.session.phase() == SessionPhase::Start
            || self.session.phase() == SessionPhase::GameOver
        {
            let (title, body) = if self.session.phase() == SessionPhase::Start {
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

    fn hold_board_widget(&self) -> PreviewBoard<HOLD_BOARD_HEIGHT> {
        let mut hold_board = PreviewBoard::new();
        if let Some(shape) = self.session.held_shape() {
            hold_board.draw_piece_in_slot(0, shape);
        }
        hold_board
    }

    fn queue_board_widget(&self) -> PreviewBoard<QUEUE_BOARD_HEIGHT> {
        let mut queue_board = PreviewBoard::new();
        for (i, shape) in self
            .session
            .next_queue()
            .iter()
            .take(PREVIEW_QUEUE_SIZE)
            .enumerate()
        {
            queue_board.draw_piece_in_slot(i, *shape);
        }
        queue_board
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

    let status = app.game_loop(terminal);

    crossterm::execute!(std::io::stderr(), terminal::LeaveAlternateScreen)?;
    terminal::disable_raw_mode()?;

    status?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::ActivePiece;
    use session::GameSession;

    #[test]
    fn vertical_i_piece_can_reach_left_wall() {
        let mut session = GameSession::new();
        session.set_active_piece(Some(ActivePiece {
            pos: Vec2::new(3isize, 0isize),
            tetromino: Tetromino::new(TetrominoShape::I, TetrominoRotation::Ninety),
        }));

        while session.try_move_active_piece(-1, 0) {}

        let ap = session.active_piece().expect("piece should exist");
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
        let mut session = GameSession::new();
        let mut seen = [false; 7];

        for _ in 0..7 {
            let shape = session.next_shape();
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
        let mut session = GameSession::new();
        session.reset_run();
        let initial_shape = session
            .active_piece()
            .expect("spawned piece should exist")
            .tetromino
            .shape;

        assert!(session.hold_active_piece());
        let first_after_hold = session
            .active_piece()
            .expect("piece should exist after hold")
            .tetromino
            .shape;
        assert_ne!(initial_shape, first_after_hold);

        assert!(!session.hold_active_piece());
        let second_after_hold_attempt = session
            .active_piece()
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
        assert!(matches!(board.grid[GAME_SIZE.y - 1][0], Some(Colors::Red)));
        assert!(board.grid[GAME_SIZE.y - 1][1].is_none());
    }

    #[test]
    fn line_clear_scoring_table_matches_expected_values() {
        assert_eq!(engine::score_for_line_clear_count(0), 0);
        assert_eq!(engine::score_for_line_clear_count(1), 100);
        assert_eq!(engine::score_for_line_clear_count(2), 300);
        assert_eq!(engine::score_for_line_clear_count(3), 500);
        assert_eq!(engine::score_for_line_clear_count(4), 800);
    }

    #[test]
    fn drop_scoring_tables_match_expected_values() {
        assert_eq!(engine::score_for_soft_drop_cells(0), 0);
        assert_eq!(engine::score_for_soft_drop_cells(3), 3);
        assert_eq!(engine::score_for_firm_drop_cells(0), 0);
        assert_eq!(engine::score_for_firm_drop_cells(3), 6);
    }

    #[test]
    fn combo_and_b2b_tracking_progresses_correctly() {
        let mut session = GameSession::new();

        let first_tetris = session.apply_line_clear_outcome(4);
        assert_eq!(first_tetris, 800);
        assert_eq!(session.combo_display(), 0);
        assert!(session.back_to_back_active());

        let second_tetris = session.apply_line_clear_outcome(4);
        assert_eq!(second_tetris, 800 + 50 + 200);
        assert_eq!(session.combo_display(), 1);
        assert!(session.back_to_back_active());

        let single = session.apply_line_clear_outcome(1);
        assert_eq!(single, 100 + 100);
        assert_eq!(session.combo_display(), 2);
        assert!(!session.back_to_back_active());

        let no_clear = session.apply_line_clear_outcome(0);
        assert_eq!(no_clear, 0);
        assert_eq!(session.combo_display(), 0);
    }

    #[test]
    fn level_progression_matches_lines_cleared() {
        assert_eq!(engine::level_for_lines(0), 1);
        assert_eq!(engine::level_for_lines(9), 1);
        assert_eq!(engine::level_for_lines(10), 2);
        assert_eq!(engine::level_for_lines(25), 3);
    }

    #[test]
    fn gravity_speed_scales_with_level_and_has_floor() {
        assert_eq!(
            engine::gravity_frame_rate_for_level(1),
            std::time::Duration::from_millis(1000)
        );
        assert_eq!(
            engine::gravity_frame_rate_for_level(2),
            std::time::Duration::from_millis(925)
        );
        assert_eq!(
            engine::gravity_frame_rate_for_level(100),
            std::time::Duration::from_millis(100)
        );
    }

    #[test]
    fn lock_delay_has_expected_duration() {
        assert_eq!(
            engine::lock_delay_duration(),
            std::time::Duration::from_millis(500)
        );
    }

    #[test]
    fn lock_delay_threshold_check_works() {
        let now = std::time::Instant::now();
        let short = now - std::time::Duration::from_millis(100);
        let long = now - std::time::Duration::from_millis(700);
        assert!(!GameSession::should_lock_now(
            short,
            engine::lock_delay_duration()
        ));
        assert!(GameSession::should_lock_now(
            long,
            engine::lock_delay_duration()
        ));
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
        let mut session = GameSession::new();
        session.set_active_piece(Some(ActivePiece {
            pos: Vec2::new(3, 0),
            tetromino: Tetromino::new(TetrominoShape::O, TetrominoRotation::Zero),
        }));

        let distance = session.firm_drop_distance();
        assert_eq!(distance, GAME_SIZE.y - 2);
    }
}
