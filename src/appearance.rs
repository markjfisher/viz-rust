/// Rendering receives visuals, never the meaning of a simulator's cell values.
#[derive(Clone, Copy, Debug)]
pub struct CellVisual {
    pub color: [f32; 4],
    pub texture_strength: f32,
}

pub trait CellAppearance {
    fn gap(&self) -> f32;
    fn cell(&self, index: usize) -> CellVisual;
    fn controls(&mut self, ui: &mut egui::Ui) -> bool;
    /// Advance visual time, even when simulation stepping is paused.
    fn advance(&mut self, dt: f32, step_interval: f32) -> bool;
}

#[derive(Clone, Copy)]
pub struct CellColors {
    pub active: [f32; 3],
    pub inactive: [[f32; 3]; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayMode {
    Color,
    Texture,
}

/// Optional reusable presentation for binary simulations. Other simulators can
/// implement CellAppearance themselves (heat maps, several states, etc.).
pub struct BinaryAppearance {
    pub colors: CellColors,
    pub gap_percent: f32,
    pub opacity_percent: f32,
    pub mode: DisplayMode,
    pub animate: bool,
    pub fade_in_percent: f32,
    pub fade_out_percent: f32,
    pub curve: crate::transition::TransitionCurve,
    width: usize,
    levels: Vec<f32>,
    starts: Vec<f32>,
    targets: Vec<bool>,
    elapsed: Vec<f32>,
    transitioning: Vec<bool>,
}

impl BinaryAppearance {
    pub fn new(width: usize, cells: &[bool], colors: CellColors) -> Self {
        let mut appearance = Self {
            colors,
            gap_percent: 8.0,
            opacity_percent: 100.0,
            mode: DisplayMode::Color,
            animate: true,
            fade_in_percent: 65.0,
            fade_out_percent: 65.0,
            curve: Default::default(),
            width,
            levels: Vec::new(),
            starts: Vec::new(),
            targets: Vec::new(),
            elapsed: Vec::new(),
            transitioning: Vec::new(),
        };
        appearance.reset(cells);
        appearance
    }

    /// Reset/orientation changes snap to the seed and retain user settings.
    pub fn reset(&mut self, cells: &[bool]) {
        self.levels = cells.iter().map(|&v| f32::from(v)).collect();
        self.starts = self.levels.clone();
        self.targets = cells.to_vec();
        self.elapsed = vec![0.0; cells.len()];
        self.transitioning = vec![false; cells.len()];
    }

    pub fn resize(&mut self, width: usize, cells: &[bool]) {
        self.width = width;
        self.reset(cells);
    }

    pub fn transition_to(&mut self, cells: &[bool]) {
        assert_eq!(cells.len(), self.targets.len());
        for (i, &target) in cells.iter().enumerate() {
            if target != self.targets[i] {
                // Reversing mid-transition starts from the displayed level.
                self.starts[i] = self.levels[i];
                self.elapsed[i] = 0.0;
                self.targets[i] = target;
                self.transitioning[i] = true;
            }
            if !self.animate {
                self.levels[i] = f32::from(target);
                self.transitioning[i] = false;
            }
        }
    }
}

impl CellAppearance for BinaryAppearance {
    fn gap(&self) -> f32 {
        self.gap_percent.clamp(0.0, 50.0) / 100.0
    }

    fn cell(&self, index: usize) -> CellVisual {
        let level = if self.animate {
            self.levels[index]
        } else {
            f32::from(self.targets[index])
        };
        let inactive = self.colors.inactive[(index % self.width + index / self.width) % 2];
        let rgb = std::array::from_fn::<_, 3, _>(|channel| {
            inactive[channel] * (1.0 - level) + self.colors.active[channel] * level
        });
        CellVisual {
            color: [
                rgb[0],
                rgb[1],
                rgb[2],
                self.opacity_percent.clamp(0.0, 100.0) / 100.0,
            ],
            texture_strength: if self.mode == DisplayMode::Texture {
                level
            } else {
                0.0
            },
        }
    }

    fn advance(&mut self, dt: f32, step_interval: f32) -> bool {
        let mut changed = false;
        for i in 0..self.levels.len() {
            let target = f32::from(self.targets[i]);
            if !self.transitioning[i] {
                continue;
            }
            self.elapsed[i] += dt;
            let percentage = if self.targets[i] {
                self.fade_in_percent
            } else {
                self.fade_out_percent
            };
            let duration = step_interval * percentage / 100.0;
            let t = if !self.animate || duration <= 0.0 {
                1.0
            } else {
                (self.elapsed[i] / duration).clamp(0.0, 1.0)
            };
            let eased = self.curve.sample(t);
            self.levels[i] = if t >= 1.0 {
                target
            } else {
                self.starts[i] + (target - self.starts[i]) * eased
            };
            self.transitioning[i] = t < 1.0;
            changed = true;
        }

        changed
    }

    fn controls(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        changed |= ui
            .add(egui::Slider::new(&mut self.gap_percent, 0.0..=50.0).text("gap %"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut self.opacity_percent, 0.0..=100.0).text("opacity %"))
            .changed();
        ui.horizontal(|ui| {
            changed |= ui
                .selectable_value(&mut self.mode, DisplayMode::Color, "Solid colour")
                .changed();
            changed |= ui
                .selectable_value(&mut self.mode, DisplayMode::Texture, "Ring texture")
                .changed();
        });
        ui.horizontal(|ui| {
            changed |= ui.color_edit_button_rgb(&mut self.colors.active).changed();
            ui.label("On / active colour");
        });
        for (i, color) in self.colors.inactive.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                changed |= ui.color_edit_button_rgb(color).changed();
                ui.label(format!("Off colour {}", i + 1));
            });
        }
        changed |= ui
            .checkbox(&mut self.animate, "Animate state changes")
            .changed();
        ui.add_enabled_ui(self.animate, |ui| {
            changed |= ui
                .add(
                    egui::Slider::new(&mut self.fade_in_percent, 0.0..=100.0)
                        .text("fade in % of step"),
                )
                .changed();
            changed |= ui
                .add(
                    egui::Slider::new(&mut self.fade_out_percent, 0.0..=100.0)
                        .text("fade out % of step"),
                )
                .changed();
            changed |= self.curve.controls(ui);
        });
        if changed && !self.animate {
            self.transitioning.fill(false);
            for (level, &target) in self.levels.iter_mut().zip(&self.targets) {
                *level = f32::from(target);
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn appearance() -> BinaryAppearance {
        BinaryAppearance::new(
            2,
            &[false, true],
            CellColors {
                active: [1.0; 3],
                inactive: [[0.0; 3]; 2],
            },
        )
    }

    #[test]
    fn fades_reverse_smoothly_and_finish_exactly() {
        let mut a = appearance();
        a.fade_in_percent = 100.0;
        a.fade_out_percent = 50.0;
        a.transition_to(&[true, false]);
        a.advance(0.25, 1.0);
        assert!((a.cell(0).color[0] - 0.15625).abs() < 1e-6);
        assert!((a.cell(1).color[0] - 0.5).abs() < 1e-6);
        let before = a.cell(0).color;
        a.transition_to(&[false, false]);
        assert_eq!(a.cell(0).color, before);
        a.advance(0.5, 1.0);
        assert_eq!(a.cell(0).color[0], 0.0);
        assert_eq!(a.cell(1).color[0], 0.0);
        assert!(!a.advance(0.1, 1.0));
    }

    #[test]
    fn reset_disabled_animation_and_zero_duration_snap() {
        let mut a = appearance();
        a.animate = false;
        a.transition_to(&[true, false]);
        assert_eq!(a.cell(0).color[0], 1.0);
        a.animate = true;
        a.fade_out_percent = 0.0;
        a.transition_to(&[false, false]);
        a.advance(0.0, 1.0);
        assert_eq!(a.cell(0).color[0], 0.0);
        a.reset(&[false, true]);
        assert_eq!(a.cell(1).color[0], 1.0);
    }

    #[test]
    fn settled_cells_do_not_animate_and_visuals_are_presentation_only() {
        let mut a = appearance();
        a.opacity_percent = 25.0;
        a.mode = DisplayMode::Texture;
        assert!(!a.advance(0.5, 1.0));
        assert!(!a.advance(10.0, 1.0));
        assert_eq!(a.cell(1).color, [1.0, 1.0, 1.0, 0.25]);
        assert_eq!(a.cell(1).texture_strength, 1.0);
        assert_eq!(a.cell(0).texture_strength, 0.0);
        assert_eq!(a.targets, [false, true]);
    }
}
