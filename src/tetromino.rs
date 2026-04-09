use rand::seq::SliceRandom;
use ratatui::prelude as tui;

#[derive(Clone, Copy)]
pub enum Colors {
    Purple, // T
    Orange, // L
    Pink,   // J
    Red,    // S
    Green,  // Z
    Blue,   // I
    Yellow, // O
}
impl Colors {
    pub fn to_tui_color(self) -> tui::Color {
        match self {
            Colors::Purple => tui::Color::Rgb(155, 89, 182),
            Colors::Orange => tui::Color::Rgb(242, 140, 40),
            Colors::Pink => tui::Color::Rgb(241, 148, 138),
            Colors::Red => tui::Color::Red,
            Colors::Green => tui::Color::Green,
            Colors::Blue => tui::Color::Cyan,
            Colors::Yellow => tui::Color::Yellow,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveDirection {
    Down,
    Left,
    Right,
    CCW,
    CW,
    FirmDrop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TetrominoRotation {
    Zero,
    Ninety,
    OneEighty,
    TwoSeventy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TetrominoShape {
    T,
    L,
    J,
    S,
    Z,
    I,
    O,
}

impl TetrominoShape {
    pub fn all_shapes() -> [TetrominoShape; 7] {
        [
            TetrominoShape::O,
            TetrominoShape::I,
            TetrominoShape::T,
            TetrominoShape::S,
            TetrominoShape::Z,
            TetrominoShape::J,
            TetrominoShape::L,
        ]
    }

    pub fn shuffled_bag() -> [TetrominoShape; 7] {
        let mut bag = TetrominoShape::all_shapes();
        bag.shuffle(&mut rand::thread_rng());
        bag
    }

}

#[derive(Clone, Copy)]
pub struct Tetromino {
    // y, x
    pub blocks: [(usize, usize); 4],
    pub color: Colors,
    pub shape: TetrominoShape,
    pub rotation: TetrominoRotation,
}
impl Tetromino {
    pub fn new(shape: TetrominoShape, rotation: TetrominoRotation) -> Tetromino {
        type S = TetrominoShape;
        type R = TetrominoRotation;
        type C = Colors;

        match (shape, rotation) {
            (S::T, R::Zero) => Tetromino {
                blocks: [(1, 0), (1, 1), (1, 2), (0, 1)],
                color: C::Purple,
                shape: S::T,
                rotation: R::Zero,
            },
            (S::T, R::Ninety) => Tetromino {
                blocks: [(0, 1), (1, 1), (2, 1), (1, 2)],
                color: C::Purple,
                shape: S::T,
                rotation: R::Ninety,
            },
            (S::T, R::OneEighty) => Tetromino {
                blocks: [(1, 0), (1, 1), (1, 2), (2, 1)],
                color: C::Purple,
                shape: S::T,
                rotation: R::OneEighty,
            },
            (S::T, R::TwoSeventy) => Tetromino {
                blocks: [(0, 1), (1, 1), (2, 1), (1, 0)],
                color: C::Purple,
                shape: S::T,
                rotation: R::TwoSeventy,
            },

            // L
            (S::L, R::Zero) => Tetromino {
                blocks: [(1, 0), (1, 1), (1, 2), (0, 2)],
                color: C::Orange,
                shape: S::L,
                rotation: R::Zero,
            },
            (S::L, R::Ninety) => Tetromino {
                blocks: [(0, 1), (1, 1), (2, 1), (2, 2)],
                color: C::Orange,
                shape: S::L,
                rotation: R::Ninety,
            },
            (S::L, R::OneEighty) => Tetromino {
                blocks: [(1, 0), (1, 1), (1, 2), (2, 0)],
                color: C::Orange,
                shape: S::L,
                rotation: R::OneEighty,
            },
            (S::L, R::TwoSeventy) => Tetromino {
                blocks: [(0, 0), (0, 1), (1, 1), (2, 1)],
                color: C::Orange,
                shape: S::L,
                rotation: R::TwoSeventy,
            },

            // J
            (S::J, R::Zero) => Tetromino {
                blocks: [(1, 0), (1, 1), (1, 2), (0, 0)],
                color: C::Pink,
                shape: S::J,
                rotation: R::Zero,
            },
            (S::J, R::Ninety) => Tetromino {
                blocks: [(0, 1), (0, 2), (1, 1), (2, 1)],
                color: C::Pink,
                shape: S::J,
                rotation: R::Ninety,
            },
            (S::J, R::OneEighty) => Tetromino {
                blocks: [(1, 0), (1, 1), (1, 2), (2, 2)],
                color: C::Pink,
                shape: S::J,
                rotation: R::OneEighty,
            },
            (S::J, R::TwoSeventy) => Tetromino {
                blocks: [(0, 1), (1, 1), (2, 0), (2, 1)],
                color: C::Pink,
                shape: S::J,
                rotation: R::TwoSeventy,
            },

            // S
            (S::S, R::Zero) => Tetromino {
                blocks: [(1, 0), (1, 1), (0, 1), (0, 2)],
                color: C::Green,
                shape: S::S,
                rotation: R::Zero,
            },
            (S::S, R::Ninety) => Tetromino {
                blocks: [(0, 1), (1, 1), (1, 2), (2, 2)],
                color: C::Green,
                shape: S::S,
                rotation: R::Ninety,
            },
            (S::S, R::OneEighty) => Tetromino {
                blocks: [(2, 0), (2, 1), (1, 1), (1, 2)],
                color: C::Green,
                shape: S::S,
                rotation: R::OneEighty,
            },
            (S::S, R::TwoSeventy) => Tetromino {
                blocks: [(0, 0), (1, 0), (1, 1), (2, 1)],
                color: C::Green,
                shape: S::S,
                rotation: R::TwoSeventy,
            },

            // Z - The red one
            (S::Z, R::Zero) => Tetromino {
                blocks: [(0, 0), (0, 1), (1, 1), (1, 2)],
                color: C::Red,
                shape: S::Z,
                rotation: R::Zero,
            },
            (S::Z, R::Ninety) => Tetromino {
                blocks: [(0, 2), (1, 1), (1, 2), (2, 1)],
                color: C::Red,
                shape: S::Z,
                rotation: R::Ninety,
            },
            (S::Z, R::OneEighty) => Tetromino {
                blocks: [(1, 0), (1, 1), (2, 1), (2, 2)],
                color: C::Red,
                shape: S::Z,
                rotation: R::OneEighty,
            },
            (S::Z, R::TwoSeventy) => Tetromino {
                blocks: [(0, 1), (1, 0), (1, 1), (2, 0)],
                color: C::Red,
                shape: S::Z,
                rotation: R::TwoSeventy,
            },

            // I
            (S::I, R::Zero) => Tetromino {
                blocks: [(1, 0), (1, 1), (1, 2), (1, 3)],
                color: C::Blue,
                shape: S::I,
                rotation: R::Zero,
            },
            (S::I, R::Ninety) => Tetromino {
                blocks: [(0, 2), (1, 2), (2, 2), (3, 2)],
                color: C::Blue,
                shape: S::I,
                rotation: R::Ninety,
            },
            (S::I, R::OneEighty) => Tetromino {
                blocks: [(2, 0), (2, 1), (2, 2), (2, 3)],
                color: C::Blue,
                shape: S::I,
                rotation: R::OneEighty,
            },
            (S::I, R::TwoSeventy) => Tetromino {
                blocks: [(0, 1), (1, 1), (2, 1), (3, 1)],
                color: C::Blue,
                shape: S::I,
                rotation: R::TwoSeventy,
            },

            // O is all the same, thank god
            (S::O, rotation) => Tetromino {
                blocks: [(0, 0), (0, 1), (1, 0), (1, 1)],
                color: C::Yellow,
                shape: S::O,
                rotation: rotation,
            },
        }
    }

    pub fn next_rotation(self, direction: MoveDirection) -> TetrominoRotation {
        match (direction, self.rotation) {
            (MoveDirection::CW, TetrominoRotation::Zero) => TetrominoRotation::Ninety,
            (MoveDirection::CW, TetrominoRotation::Ninety) => TetrominoRotation::OneEighty,
            (MoveDirection::CW, TetrominoRotation::OneEighty) => TetrominoRotation::TwoSeventy,
            (MoveDirection::CW, TetrominoRotation::TwoSeventy) => TetrominoRotation::Zero,
            (MoveDirection::CCW, TetrominoRotation::Zero) => TetrominoRotation::TwoSeventy,
            (MoveDirection::CCW, TetrominoRotation::Ninety) => TetrominoRotation::Zero,
            (MoveDirection::CCW, TetrominoRotation::OneEighty) => TetrominoRotation::Ninety,
            (MoveDirection::CCW, TetrominoRotation::TwoSeventy) => TetrominoRotation::OneEighty,
            (_, _) => self.rotation,
        }
    }

    pub fn rotate(self, direction: MoveDirection) -> Tetromino {
        Tetromino::new(self.shape, self.next_rotation(direction))
    }

    pub fn srs_kicks(self, direction: MoveDirection) -> &'static [(isize, isize); 5] {
        let from = self.rotation;
        let to = self.next_rotation(direction);
        if from == to {
            return &[(0, 0), (0, 0), (0, 0), (0, 0), (0, 0)];
        }
        match self.shape {
            TetrominoShape::O => &[(0, 0), (0, 0), (0, 0), (0, 0), (0, 0)],
            TetrominoShape::I => i_kicks(from, to),
            _ => jlstz_kicks(from, to),
        }
    }
}

// SRS kick offsets adapted for screen coordinates (x right positive, y down positive).
fn jlstz_kicks(from: TetrominoRotation, to: TetrominoRotation) -> &'static [(isize, isize); 5] {
    use TetrominoRotation as R;
    match (from, to) {
        (R::Zero, R::Ninety) => &[(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)],
        (R::Ninety, R::Zero) => &[(0, 0), (1, 0), (1, 1), (0, -2), (1, -2)],
        (R::Ninety, R::OneEighty) => &[(0, 0), (1, 0), (1, 1), (0, -2), (1, -2)],
        (R::OneEighty, R::Ninety) => &[(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)],
        (R::OneEighty, R::TwoSeventy) => &[(0, 0), (1, 0), (1, -1), (0, 2), (1, 2)],
        (R::TwoSeventy, R::OneEighty) => &[(0, 0), (-1, 0), (-1, 1), (0, -2), (-1, -2)],
        (R::TwoSeventy, R::Zero) => &[(0, 0), (-1, 0), (-1, 1), (0, -2), (-1, -2)],
        (R::Zero, R::TwoSeventy) => &[(0, 0), (1, 0), (1, -1), (0, 2), (1, 2)],
        _ => &[(0, 0), (0, 0), (0, 0), (0, 0), (0, 0)],
    }
}

fn i_kicks(from: TetrominoRotation, to: TetrominoRotation) -> &'static [(isize, isize); 5] {
    use TetrominoRotation as R;
    match (from, to) {
        (R::Zero, R::Ninety) => &[(0, 0), (-2, 0), (1, 0), (-2, 1), (1, -2)],
        (R::Ninety, R::Zero) => &[(0, 0), (2, 0), (-1, 0), (2, -1), (-1, 2)],
        (R::Ninety, R::OneEighty) => &[(0, 0), (-1, 0), (2, 0), (-1, -2), (2, 1)],
        (R::OneEighty, R::Ninety) => &[(0, 0), (1, 0), (-2, 0), (1, 2), (-2, -1)],
        (R::OneEighty, R::TwoSeventy) => &[(0, 0), (2, 0), (-1, 0), (2, -1), (-1, 2)],
        (R::TwoSeventy, R::OneEighty) => &[(0, 0), (-2, 0), (1, 0), (-2, 1), (1, -2)],
        (R::TwoSeventy, R::Zero) => &[(0, 0), (1, 0), (-2, 0), (1, 2), (-2, -1)],
        (R::Zero, R::TwoSeventy) => &[(0, 0), (-1, 0), (2, 0), (-1, -2), (2, 1)],
        _ => &[(0, 0), (0, 0), (0, 0), (0, 0), (0, 0)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted_blocks(blocks: &[(usize, usize); 4]) -> Vec<(usize, usize)> {
        let mut v = blocks.to_vec();
        v.sort_unstable();
        v
    }

    fn rotate_cw_3x3((y, x): (usize, usize)) -> (usize, usize) {
        (x, 2 - y)
    }

    fn rotate_cw_4x4((y, x): (usize, usize)) -> (usize, usize) {
        (x, 3 - y)
    }

    fn expected_cw(shape: TetrominoShape, blocks: &[(usize, usize); 4]) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = blocks
            .iter()
            .copied()
            .map(|b| match shape {
                TetrominoShape::I => rotate_cw_4x4(b),
                TetrominoShape::O => b,
                _ => rotate_cw_3x3(b),
            })
            .collect();
        out.sort_unstable();
        out
    }

    #[test]
    fn each_rotation_has_four_unique_blocks() {
        let shapes = [
            TetrominoShape::T,
            TetrominoShape::L,
            TetrominoShape::J,
            TetrominoShape::S,
            TetrominoShape::Z,
            TetrominoShape::I,
            TetrominoShape::O,
        ];
        let rotations = [
            TetrominoRotation::Zero,
            TetrominoRotation::Ninety,
            TetrominoRotation::OneEighty,
            TetrominoRotation::TwoSeventy,
        ];

        for shape in shapes {
            for rotation in rotations {
                let t = Tetromino::new(shape, rotation);
                let mut unique = sorted_blocks(&t.blocks);
                unique.dedup();
                assert_eq!(
                    unique.len(),
                    4,
                    "shape+rotation has duplicate blocks: {:?} {:?}",
                    shape as u8,
                    rotation as u8
                );
            }
        }
    }

    #[test]
    fn rotation_tables_match_geometric_cw_rotation() {
        let shapes = [
            TetrominoShape::T,
            TetrominoShape::L,
            TetrominoShape::J,
            TetrominoShape::S,
            TetrominoShape::Z,
            TetrominoShape::I,
            TetrominoShape::O,
        ];
        let rotations = [
            TetrominoRotation::Zero,
            TetrominoRotation::Ninety,
            TetrominoRotation::OneEighty,
            TetrominoRotation::TwoSeventy,
        ];

        for shape in shapes {
            for rotation in rotations {
                let current = Tetromino::new(shape, rotation);
                let next = current.rotate(MoveDirection::CW);
                let expected = expected_cw(shape, &current.blocks);
                let actual = sorted_blocks(&next.blocks);
                assert_eq!(actual, expected);
            }
        }
    }

    #[test]
    fn srs_kick_samples_match_expected_offsets() {
        let t0 = Tetromino::new(TetrominoShape::T, TetrominoRotation::Zero);
        assert_eq!(
            t0.srs_kicks(MoveDirection::CW),
            &[(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)]
        );

        let t90 = Tetromino::new(TetrominoShape::T, TetrominoRotation::Ninety);
        assert_eq!(
            t90.srs_kicks(MoveDirection::CCW),
            &[(0, 0), (1, 0), (1, 1), (0, -2), (1, -2)]
        );

        let i0 = Tetromino::new(TetrominoShape::I, TetrominoRotation::Zero);
        assert_eq!(
            i0.srs_kicks(MoveDirection::CW),
            &[(0, 0), (-2, 0), (1, 0), (-2, 1), (1, -2)]
        );
    }

    #[test]
    fn shuffled_bag_has_each_shape_exactly_once() {
        let bag = TetrominoShape::shuffled_bag();
        let mut seen = [false; 7];
        for shape in bag {
            let idx = match shape {
                TetrominoShape::T => 0,
                TetrominoShape::L => 1,
                TetrominoShape::J => 2,
                TetrominoShape::S => 3,
                TetrominoShape::Z => 4,
                TetrominoShape::I => 5,
                TetrominoShape::O => 6,
            };
            assert!(!seen[idx], "duplicate shape found in bag");
            seen[idx] = true;
        }
        assert!(seen.into_iter().all(|x| x));
    }
}
