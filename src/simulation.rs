#[derive(Clone, Copy)]
pub struct CellColors {
    pub active: [f32; 3],
    pub inactive: [[f32; 3]; 2],
}

/// Simulation state is independent of its 3D presentation and the GPU.
pub trait Simulation {
    fn name(&self) -> &str;
    /// The board declares the simulation's required cell geometry and topology.
    fn board(&self) -> &crate::board::Board;
    /// Change layout and re-seed when supported; return whether state changed.
    /// Non-hex simulators leave this as a no-op.
    fn set_hex_orientation(&mut self, _: crate::board::hex::HexOrientation) -> bool {
        false
    }
    fn active_label(&self) -> &str;
    fn description(&self) -> &str;
    fn colors(&self) -> CellColors;
    fn cells(&self) -> &[bool];
    fn generation(&self) -> u64;
    fn step(&mut self);
    fn reset(&mut self);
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
    use crate::simulations::life::Life;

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
