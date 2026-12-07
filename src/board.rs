pub mod hex;

use glam::Vec2;
use hex::HexBoard;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellGeometry {
    Square,
    Hex,
}

impl CellGeometry {
    pub fn name(self) -> &'static str {
        match self {
            Self::Square => "Squares",
            Self::Hex => "Hexagons",
        }
    }
}

/// Common rendering/simulation interface; hex-specific topology lives in HexBoard.
#[derive(Clone, Debug)]
pub struct Board {
    kind: BoardKind,
}

#[derive(Clone, Debug)]
enum BoardKind {
    Square { width: usize, height: usize },
    Hex(HexBoard),
}

impl From<HexBoard> for Board {
    fn from(board: HexBoard) -> Self {
        Self {
            kind: BoardKind::Hex(board),
        }
    }
}

impl Board {
    pub fn square(width: usize, height: usize) -> Self {
        assert!(
            width >= 3 && height >= 3,
            "Boards need at least 3 cells per axis"
        );
        Self {
            kind: BoardKind::Square { width, height },
        }
    }

    pub fn as_hex(&self) -> Option<&HexBoard> {
        match &self.kind {
            BoardKind::Hex(board) => Some(board),
            _ => None,
        }
    }

    pub fn geometry(&self) -> CellGeometry {
        match self.kind {
            BoardKind::Square { .. } => CellGeometry::Square,
            BoardKind::Hex(_) => CellGeometry::Hex,
        }
    }

    pub fn dimensions(&self) -> (usize, usize) {
        match &self.kind {
            BoardKind::Square { width, height } => (*width, *height),
            BoardKind::Hex(board) => board.dimensions(),
        }
    }

    pub fn len(&self) -> usize {
        let (width, height) = self.dimensions();
        width * height
    }

    pub fn neighbours(&self, index: usize) -> impl Iterator<Item = usize> {
        assert!(index < self.len());
        let (indices, count) = match &self.kind {
            BoardKind::Hex(board) => {
                let mut indices = [0; 8];
                indices[..6].copy_from_slice(&board.neighbours(index));
                (indices, 6)
            }
            BoardKind::Square { width, height } => {
                let col = (index % width) as isize;
                let row = (index / width) as isize;
                let indices = [
                    (-1, -1),
                    (0, -1),
                    (1, -1),
                    (-1, 0),
                    (1, 0),
                    (-1, 1),
                    (0, 1),
                    (1, 1),
                ]
                .map(|(dx, dy)| {
                    (row + dy).rem_euclid(*height as isize) as usize * width
                        + (col + dx).rem_euclid(*width as isize) as usize
                });
                (indices, 8)
            }
        };
        indices.into_iter().take(count)
    }

    pub fn center(&self, index: usize) -> Vec2 {
        assert!(index < self.len());
        match &self.kind {
            BoardKind::Hex(board) => board.center(index),
            BoardKind::Square { width, height } => {
                Vec2::new((index % width) as f32 + 0.5, (index / width) as f32 + 0.5)
                    / Vec2::new(*width as f32, *height as f32)
            }
        }
    }

    pub fn corners(&self, index: usize, inset: f32) -> Vec<Vec2> {
        match &self.kind {
            BoardKind::Hex(board) => board.corners(index, inset).to_vec(),
            BoardKind::Square { width, height } => {
                let center = self.center(index);
                let scale = Vec2::new(*width as f32, *height as f32);
                [
                    Vec2::new(-0.5, -0.5),
                    Vec2::new(0.5, -0.5),
                    Vec2::new(0.5, 0.5),
                    Vec2::new(-0.5, 0.5),
                ]
                .map(|p| center + p * (1.0 - inset) / scale)
                .to_vec()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn square_adjacency_is_unique_reciprocal_and_wraps() {
        let board = Board::square(5, 6);
        for i in 0..board.len() {
            let neighbours: HashSet<_> = board.neighbours(i).collect();
            assert_eq!(neighbours.len(), 8);
            assert!(!neighbours.contains(&i));
            for j in neighbours {
                assert!(board.neighbours(j).any(|n| n == i));
            }
        }
        assert!(board.neighbours(0).any(|j| j == 4));
        assert!(board.neighbours(0).any(|j| j / 5 == 5));
    }
}
