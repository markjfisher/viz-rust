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
    last_interval: f32,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            paused: false,
            steps_per_second: 6.0,
            accumulator: 0.0,
            last_interval: 1.0 / 6.0,
        }
    }
}

impl Playback {
    // Give 0–2 steps/s twenty slider positions and 3–30 another twenty-eight.
    pub fn rate_from_slider(position: f64) -> f32 {
        let position = position.round().clamp(0.0, 48.0);
        if position <= 20.0 {
            (position / 10.0) as f32
        } else {
            (position - 18.0) as f32
        }
    }

    pub fn slider_from_rate(rate: f32) -> f64 {
        let position = if rate <= 2.0 {
            rate as f64 * 10.0
        } else {
            rate as f64 + 18.0
        };
        // f32 tenths are not exact: 1.3 would otherwise become 12.9999995.
        // Return an exact slider stop so egui does not correct it every frame.
        position.round().clamp(0.0, 48.0)
    }

    pub fn clear_pending(&mut self) {
        self.accumulator = 0.0;
    }

    pub fn advance(&mut self, dt: f32, simulation: &mut dyn Simulation) -> bool {
        if self.steps_per_second > 0.0 {
            self.last_interval = 1.0 / self.steps_per_second;
        }
        let interval = self.last_interval;
        if self.paused || self.steps_per_second <= 0.0 {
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
    fn speed_slider_has_fine_slow_steps_and_coarse_fast_steps() {
        for position in 0..=48 {
            let rate = Playback::rate_from_slider(position as f64);
            let expected = if position <= 20 {
                position as f32 / 10.0
            } else {
                (position - 18) as f32
            };
            assert_eq!(rate, expected);
            assert_eq!(
                Playback::rate_from_slider(Playback::slider_from_rate(rate)),
                rate
            );
        }
    }

    #[test]
    fn slow_ticks_and_zero_speed_finish_fades_without_advancing() {
        let mut simulation = Life::new(8, 8);
        let mut playback = Playback {
            steps_per_second: 0.1,
            ..Default::default()
        };
        for _ in 0..39 {
            playback.advance(0.25, &mut simulation);
        }
        assert_eq!(simulation.generation(), 0);
        playback.advance(0.25, &mut simulation);
        assert_eq!(simulation.generation(), 1);
        playback.steps_per_second = 0.0;
        for _ in 0..40 {
            playback.advance(0.25, &mut simulation);
        }
        assert_eq!(simulation.generation(), 1);
        assert!(!simulation.appearance_mut().advance(0.0, 10.0));
        playback.steps_per_second = 0.1;
        playback.advance(0.25, &mut simulation);
        assert_eq!(simulation.generation(), 1);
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
