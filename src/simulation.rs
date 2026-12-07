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
    /// Resize and re-seed, retaining appearance settings. Returns false for
    /// unchanged or unsupported dimensions; callers supply validated sizes.
    fn resize(&mut self, width: usize, height: usize) -> bool;
    fn active_label(&self) -> &str;
    fn description(&self) -> &str;
    fn appearance(&self) -> &dyn crate::appearance::CellAppearance;
    fn appearance_mut(&mut self) -> &mut dyn crate::appearance::CellAppearance;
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
        let interval = 1.0 / self.steps_per_second;
        if self.paused {
            self.clear_pending();
            return simulation.appearance_mut().advance(dt.min(0.25), interval);
        }
        // Split visual time at simulation ticks. This gives the same transition
        // phase at a given time regardless of the display's refresh rate.
        let mut remaining = dt.min(0.25);
        let mut changed = false;
        while remaining > 0.0 {
            let slice = remaining.min((interval - self.accumulator).max(0.0));
            changed |= simulation.appearance_mut().advance(slice, interval);
            self.accumulator += slice;
            remaining -= slice;
            if self.accumulator >= interval {
                simulation.step();
                self.accumulator -= interval;
                changed = true;
            }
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
        for i in 0..a.cells().len() {
            assert_eq!(a.appearance().cell(i).color, b.appearance().cell(i).color);
        }
        clock_a.paused = true;
        clock_a.advance(10.0, &mut a);
        // Pausing does not strand halfway-faded cells or advance generations.
        assert!(!a.appearance_mut().advance(0.0, 1.0 / 8.0));
        clock_a.paused = false;
        clock_a.advance(0.0, &mut a);
        assert_eq!(a.generation(), 8);
    }
}
