use anyhow::{Result, bail};

use crate::{
    appearance::{BinaryAppearance, CellAppearance, CellColors},
    board::{
        Board,
        hex::{HexBoard, HexOrientation},
    },
    simulation::Simulation,
};

/// Published AoC 2020 Day 24 example (20 walks; 10 black tiles initially).
const EXAMPLE: &str = include_str!("day24-example.txt");

/// AoC's B2/S12 rule on a finite, wrapping hex board.
/// true means black; false means white. Updates are simultaneous.
pub struct HexFloor {
    board: Board,
    appearance: BinaryAppearance,
    initial: Vec<bool>,
    seed: Vec<(isize, isize)>,
    cells: Vec<bool>,
    next: Vec<bool>,
    generation: u64,
}

impl HexFloor {
    pub fn example(width: usize, height: usize, orientation: HexOrientation) -> Self {
        Self::from_paths(width, height, orientation, EXAMPLE)
            .expect("The bundled Day 24 example is valid")
    }

    pub fn from_paths(
        width: usize,
        height: usize,
        orientation: HexOrientation,
        input: &str,
    ) -> Result<Self> {
        let board = HexBoard::new(width, height, orientation);
        let seed = input
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(walk)
            .collect::<Result<Vec<_>>>()?;
        let initial = Self::seed_cells(&board, &seed);
        Ok(Self {
            appearance: BinaryAppearance::new(
                width,
                &initial,
                CellColors {
                    active: [0.018, 0.025, 0.04],
                    inactive: [[0.78, 0.84, 0.90]; 2],
                },
            ),
            board: board.into(),
            cells: initial.clone(),
            next: vec![false; initial.len()],
            initial,
            seed,
            generation: 0,
        })
    }

    fn seed_cells(board: &HexBoard, seed: &[(isize, isize)]) -> Vec<bool> {
        let (width, height) = board.dimensions();
        let (origin_q, origin_r) = board.axial(height / 2 * width + width / 2);
        let mut cells = vec![false; board.len()];
        for &(q, r) in seed {
            let index = board.index(origin_q + q, origin_r + r);
            cells[index] = !cells[index];
        }
        cells
    }
}

/// Axial directions: E=(1,0), SE=(0,1), SW=(-1,1), W=(-1,0),
/// NW=(0,-1), NE=(1,-1). Opposite walks cancel exactly.
fn walk(path: &str) -> Result<(isize, isize)> {
    let mut directions = path.bytes();
    let (mut q, mut r) = (0, 0);
    while let Some(first) = directions.next() {
        let (dq, dr) = match first {
            b'e' => (1, 0),
            b'w' => (-1, 0),
            b'n' => match directions.next() {
                Some(b'e') => (1, -1),
                Some(b'w') => (0, -1),
                _ => bail!("Invalid north direction in {path:?}"),
            },
            b's' => match directions.next() {
                Some(b'e') => (0, 1),
                Some(b'w') => (-1, 1),
                _ => bail!("Invalid south direction in {path:?}"),
            },
            _ => bail!("Invalid hex direction in {path:?}"),
        };
        q += dq;
        r += dr;
    }
    Ok((q, r))
}

fn next_black(black: bool, neighbours: usize) -> bool {
    neighbours == 2 || (black && neighbours == 1)
}

impl Simulation for HexFloor {
    fn resize(&mut self, width: usize, height: usize) -> bool {
        let orientation = self.board.as_hex().unwrap().orientation();
        if width < 4
            || height < 4
            || self.board.dimensions() == (width, height)
            || (orientation == HexOrientation::Pointy && !height.is_multiple_of(2))
            || (orientation == HexOrientation::Flat && !width.is_multiple_of(2))
        {
            return false;
        }
        let board = HexBoard::new(width, height, orientation);
        self.initial = Self::seed_cells(&board, &self.seed);
        self.cells = vec![false; board.len()];
        self.next = vec![false; board.len()];
        self.board = board.into();
        self.appearance.resize(width, &self.initial);
        self.reset();
        true
    }

    fn set_hex_orientation(&mut self, orientation: HexOrientation) -> bool {
        let hex = self.board.as_hex().unwrap();
        if hex.orientation() == orientation || !hex.supports_orientation(orientation) {
            return false;
        }
        let (width, height) = self.board.dimensions();
        // A rectangular torus has different seam identifications in each layout.
        // Re-seed instead of silently changing adjacency under a running pattern.
        let board = HexBoard::new(width, height, orientation);
        self.initial = Self::seed_cells(&board, &self.seed);
        self.board = board.into();
        self.reset();
        true
    }

    fn appearance(&self) -> &dyn CellAppearance {
        &self.appearance
    }
    fn appearance_mut(&mut self) -> &mut dyn CellAppearance {
        &mut self.appearance
    }

    fn name(&self) -> &str {
        "AoC 2020 · Day 24"
    }
    fn description(&self) -> &str {
        "Hex floor · B2/S12 · six neighbours"
    }
    fn active_label(&self) -> &str {
        "black"
    }
    fn board(&self) -> &Board {
        &self.board
    }
    fn cells(&self) -> &[bool] {
        &self.cells
    }
    fn generation(&self) -> u64 {
        self.generation
    }
    fn reset(&mut self) {
        self.cells.copy_from_slice(&self.initial);
        self.generation = 0;
        self.appearance.reset(&self.cells);
    }
    fn step(&mut self) {
        for (i, &black) in self.cells.iter().enumerate() {
            let neighbours = self.board.neighbours(i).filter(|&j| self.cells[j]).count();
            self.next[i] = next_black(black, neighbours);
        }
        std::mem::swap(&mut self.cells, &mut self.next);
        self.generation += 1;
        self.appearance.transition_to(&self.cells);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orientation_change_reseeds_and_same_or_invalid_orientation_is_a_noop() {
        let mut floor = HexFloor::example(8, 8, HexOrientation::Pointy);
        floor.step();
        assert!(floor.set_hex_orientation(HexOrientation::Flat));
        let expected = HexFloor::example(8, 8, HexOrientation::Flat);
        assert_eq!(floor.cells(), expected.cells());
        assert_eq!(floor.generation(), 0);
        floor.step();
        assert!(!floor.set_hex_orientation(HexOrientation::Flat));
        assert_eq!(floor.generation(), 1);
        assert!(floor.set_hex_orientation(HexOrientation::Pointy));
        assert_eq!(
            floor.cells(),
            HexFloor::example(8, 8, HexOrientation::Pointy).cells()
        );

        let mut floor = HexFloor::example(5, 6, HexOrientation::Pointy);
        let before = floor.cells().to_vec();
        assert!(!floor.set_hex_orientation(HexOrientation::Flat));
        assert_eq!(floor.cells(), before);
        assert_eq!(
            floor.board().as_hex().unwrap().orientation(),
            HexOrientation::Pointy
        );
    }

    #[test]
    fn all_rule_cases() {
        for n in 0..=6 {
            assert_eq!(next_black(true, n), n == 1 || n == 2);
            assert_eq!(next_black(false, n), n == 2);
        }
    }

    #[test]
    fn walks_toggle_tiles_and_reject_invalid_directions() {
        assert_eq!(walk("nwwswee").unwrap(), (0, 0));
        assert_eq!(walk("esew").unwrap(), (0, 1));
        for bad in ["n", "s", "neeX", "sn", "north"] {
            assert!(walk(bad).is_err());
        }
        let floor =
            HexFloor::from_paths(8, 8, HexOrientation::Pointy, "esew\nesew\nnwwswee").unwrap();
        assert_eq!(floor.cells.iter().filter(|&&v| v).count(), 1);
    }

    #[test]
    fn published_example_counts_through_day_100_and_reset() {
        // Large enough that no activity can reach a boundary in 100 steps.
        // This validates the puzzle's unbounded-grid results with our same engine.
        for orientation in [HexOrientation::Pointy, HexOrientation::Flat] {
            let mut floor = HexFloor::example(240, 240, orientation);
            let counts = [
                (0, 10),
                (1, 15),
                (2, 12),
                (3, 25),
                (4, 14),
                (5, 23),
                (6, 28),
                (7, 41),
                (8, 37),
                (9, 49),
                (10, 37),
                (20, 132),
                (30, 259),
                (40, 406),
                (50, 566),
                (60, 788),
                (70, 1106),
                (80, 1373),
                (90, 1844),
                (100, 2208),
            ];
            for (day, expected) in counts {
                while floor.generation() < day {
                    floor.step();
                }
                assert_eq!(
                    floor.cells.iter().filter(|&&v| v).count(),
                    expected,
                    "day {day}"
                );
            }
            floor.reset();
            assert_eq!(floor.generation(), 0);
            assert_eq!(floor.cells.iter().filter(|&&v| v).count(), 10);
            floor.step();
            assert_eq!(floor.cells.iter().filter(|&&v| v).count(), 15);
        }
    }
}
