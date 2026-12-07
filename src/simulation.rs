/// Simulation state is independent of its geometric presentation and the GPU.
pub trait Simulation {
    fn name(&self) -> &str;
    fn dimensions(&self) -> (usize, usize);
    fn cells(&self) -> &[bool];
    fn generation(&self) -> u64;
    fn step(&mut self);
    fn reset(&mut self);
}

pub struct Life {
    width: usize,
    height: usize,
    cells: Vec<bool>,
    next: Vec<bool>,
    generation: u64,
}

impl Life {
    pub fn new(width: usize, height: usize) -> Self {
        assert!(width >= 3 && height >= 3);
        let mut life = Self {
            width,
            height,
            cells: vec![false; width * height],
            next: vec![false; width * height],
            generation: 0,
        };
        life.reset();
        life
    }
}

impl Simulation for Life {
    fn name(&self) -> &str {
        "Conway's Life"
    }
    fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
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
    }

    fn step(&mut self) {
        for y in 0..self.height {
            for x in 0..self.width {
                let mut neighbours = 0;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = (x as isize + dx).rem_euclid(self.width as isize) as usize;
                        let ny = (y as isize + dy).rem_euclid(self.height as isize) as usize;
                        neighbours += usize::from(self.cells[ny * self.width + nx]);
                    }
                }
                let i = y * self.width + x;
                self.next[i] = neighbours == 3 || (self.cells[i] && neighbours == 2);
            }
        }
        std::mem::swap(&mut self.cells, &mut self.next);
        self.generation += 1;
    }
}

/// Fixed simulation ticks; rendering and camera movement retain their own pace.
pub struct Playback {
    pub paused: bool,
    pub steps_per_second: f32,
    accumulator: f32,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            paused: false,
            steps_per_second: 6.0,
            accumulator: 0.0,
        }
    }
}

impl Playback {
    pub fn clear_pending(&mut self) {
        self.accumulator = 0.0;
    }

    pub fn advance(&mut self, dt: f32, simulation: &mut dyn Simulation) -> bool {
        if self.paused {
            self.clear_pending();
            return false;
        }
        // Bound catch-up after a stall or debugger pause.
        self.accumulator += dt.min(0.25);
        let interval = 1.0 / self.steps_per_second;
        let mut changed = false;
        while self.accumulator >= interval {
            simulation.step();
            self.accumulator -= interval;
            changed = true;
        }
        changed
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

    #[test]
    fn playback_is_independent_of_render_frequency_and_pause_discards_time() {
        let mut a = Life::new(8, 8);
        let mut b = Life::new(8, 8);
        let mut clock_a = Playback {
            steps_per_second: 8.0,
            ..Default::default()
        };
        let mut clock_b = Playback {
            steps_per_second: 8.0,
            ..Default::default()
        };
        for _ in 0..64 {
            clock_a.advance(1.0 / 64.0, &mut a);
        }
        for _ in 0..16 {
            clock_b.advance(1.0 / 16.0, &mut b);
        }
        assert_eq!(a.generation(), 8);
        assert_eq!(a.cells(), b.cells());
        clock_a.paused = true;
        clock_a.advance(10.0, &mut a);
        clock_a.paused = false;
        clock_a.advance(0.0, &mut a);
        assert_eq!(a.generation(), 8);
    }
}
