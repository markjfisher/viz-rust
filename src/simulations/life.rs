use crate::{
    appearance::{BinaryAppearance, CellAppearance, CellColors},
    board::Board,
    simulation::Simulation,
};

pub struct Life {
    board: Board,
    appearance: BinaryAppearance,
    cells: Vec<bool>,
    next: Vec<bool>,
    generation: u64,
}

impl Life {
    pub fn new(width: usize, height: usize) -> Self {
        assert!(width >= 3 && height >= 3);
        let mut life = Self {
            board: Board::square(width, height),
            appearance: BinaryAppearance::new(
                width,
                &vec![false; width * height],
                CellColors {
                    active: [0.12, 0.85, 0.64],
                    inactive: [[0.065, 0.12, 0.20], [0.09, 0.17, 0.26]],
                },
            ),
            cells: vec![false; width * height],
            next: vec![false; width * height],
            generation: 0,
        };
        life.reset();
        life
    }
}

impl Simulation for Life {
    fn resize(&mut self, width: usize, height: usize) -> bool {
        if width < 3 || height < 3 || self.board.dimensions() == (width, height) {
            return false;
        }
        self.board = Board::square(width, height);
        self.cells = vec![false; width * height];
        self.next = vec![false; width * height];
        self.appearance.resize(width, &self.cells);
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
        "Conway's Life"
    }
    fn board(&self) -> &Board {
        &self.board
    }
    fn active_label(&self) -> &str {
        "alive"
    }
    fn description(&self) -> &str {
        "Square Life · B3/S23 · eight neighbours"
    }
    fn cells(&self) -> &[bool] {
        &self.cells
    }
    fn generation(&self) -> u64 {
        self.generation
    }

    fn reset(&mut self) {
        // Repeatable seed makes debugging and comparing surface mappings easy.
        let mut seed = 0x1234_5678_u32;
        for cell in &mut self.cells {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            *cell = seed % 100 < 32;
        }
        self.generation = 0;
        self.appearance.reset(&self.cells);
    }

    fn step(&mut self) {
        for (i, &alive) in self.cells.iter().enumerate() {
            let neighbours = self.board.neighbours(i).filter(|&j| self.cells[j]).count();
            self.next[i] = neighbours == 3 || (alive && neighbours == 2);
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
    fn blinker_wraps_across_the_seam() {
        let mut life = Life::new(5, 5);
        life.cells.fill(false);
        for x in [4, 0, 1] {
            life.cells[2 * 5 + x] = true;
        }
        let initial = life.cells.clone();
        life.step();
        let alive: Vec<_> = life
            .cells
            .iter()
            .enumerate()
            .filter_map(|(i, &cell)| cell.then_some(i))
            .collect();
        assert_eq!(alive, vec![5, 10, 15]);
        life.step();
        assert_eq!(life.cells, initial);
    }
}
