/// Rendering receives visuals, never the meaning of a simulator's cell values.
#[derive(Clone, Copy, Debug)]
pub struct CellVisual {
    /// Base RGBA; normal_colour_weight adds the surface's RGB contribution.
    /// Custom appearances can set the weight to zero for plain colours.
    pub color: [f32; 4],
    pub normal_colour_weight: f32,
    pub off_saturation: f32,
    pub texture_strength: f32,
}

impl CellVisual {
    /// Resolve material colour against the outward world-space surface normal.
    /// This stays independent of the camera and front/back lighting.
    pub fn surface_color(self, normal: glam::Vec3) -> [f32; 4] {
        let normal_rgb = normal.normalize_or_zero() * 0.5 + glam::Vec3::splat(0.5);
        // HSV-style saturation: keep the brightest channel (value) fixed,
        // and push the other channels away from it. Clamp boosted channels.
        let value = glam::Vec3::splat(normal_rgb.max_element());
        let normal_rgb = (value + (normal_rgb - value) * self.off_saturation)
            .clamp(glam::Vec3::ZERO, glam::Vec3::ONE);
        let mut color = self.color;
        for channel in 0..3 {
            color[channel] += normal_rgb[channel] * self.normal_colour_weight;
        }
        color
    }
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
    pub off_opacity_percent: f32,
    pub off_saturation: f32,
    pub mode: DisplayMode,
    pub animate: bool,
    pub fade_in_percent: f32,
    pub fade_out_percent: f32,
    pub curve: crate::transition::TransitionCurve,
    levels: Vec<f32>,
    starts: Vec<f32>,
    targets: Vec<bool>,
    elapsed: Vec<f32>,
    transitioning: Vec<bool>,
}

impl BinaryAppearance {
    pub fn new(cells: &[bool], colors: CellColors) -> Self {
        let mut appearance = Self {
            colors,
            gap_percent: 8.0,
            off_opacity_percent: 100.0,
            off_saturation: 1.0,
            mode: DisplayMode::Color,
            animate: true,
            fade_in_percent: 65.0,
            fade_out_percent: 65.0,
            curve: Default::default(),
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
        let off_alpha = self.off_opacity_percent.clamp(0.0, 100.0) / 100.0;
        let off_weight = off_alpha * (1.0 - level);
        let alpha = off_weight + level;
        // Interpolate premultiplied endpoints so invisible off RGB cannot
        // flash during a fade. Convert back to straight alpha for the existing
        // renderer's SrcAlpha blending. Zero-alpha fragments carry zero RGB.
        let inverse_alpha = if alpha > 0.0 { alpha.recip() } else { 0.0 };
        let rgb = self
            .colors
            .active
            .map(|channel| channel * level * inverse_alpha);
        CellVisual {
            color: [rgb[0], rgb[1], rgb[2], alpha],
            normal_colour_weight: off_weight * inverse_alpha,
            off_saturation: self.off_saturation,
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
            .add(
                egui::Slider::new(&mut self.off_opacity_percent, 0.0..=100.0).text("off opacity %"),
            )
            .changed();
        changed |= ui
            .add(
                egui::Slider::new(&mut self.off_saturation, 0.0..=4.0)
                    .text("off saturation")
                    .suffix("×"),
            )
            .changed();
        ui.small("1× is the original normal palette; 2–4× boosts vivid colours.");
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
        ui.small("Off colour follows the surface normal; on cells are fully opaque.");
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
        BinaryAppearance::new(&[false, true], CellColors { active: [1.0; 3] })
    }

    #[test]
    fn saturation_boosts_off_colour_without_changing_on_colour_or_alpha() {
        let mut a = appearance();
        a.off_opacity_percent = 25.0;
        let normal = glam::Vec3::Z;
        assert_eq!(a.cell(0).surface_color(normal), [0.5, 0.5, 1.0, 0.25]);
        a.off_saturation = 2.0;
        assert_eq!(a.cell(0).surface_color(normal), [0.0, 0.0, 1.0, 0.25]);
        a.colors.active = [0.2, 0.4, 0.6];
        for saturation in [0.0, 1.0, 2.0, 4.0] {
            a.off_saturation = saturation;
            assert_eq!(a.cell(1).surface_color(normal), [0.2, 0.4, 0.6, 1.0]);
        }
        a.off_saturation = 0.0;
        assert_eq!(a.cell(0).surface_color(normal), [1.0, 1.0, 1.0, 0.25]);
    }

    #[test]
    fn transparent_off_fades_never_add_bright_normal_colours() {
        let mut a = appearance();
        a.colors.active = [0.01, 0.02, 0.08];
        a.off_saturation = 4.0;
        a.off_opacity_percent = 0.0;
        a.fade_in_percent = 100.0;
        a.fade_out_percent = 100.0;
        a.transition_to(&[true, false]);
        for _ in 0..20 {
            a.advance(0.05, 1.0);
            for i in 0..2 {
                for normal in [glam::Vec3::X, glam::Vec3::Y, glam::Vec3::Z] {
                    let color = a.cell(i).surface_color(normal);
                    for (channel, &target) in a.colors.active.iter().enumerate() {
                        let contribution = color[channel] * color[3];
                        assert!((contribution - target * a.levels[i]).abs() < 1e-6);
                        assert!(color[channel] <= target + 1e-6);
                    }
                }
            }
        }
    }

    #[test]
    fn partially_visible_off_colour_blends_premultiplied_endpoints() {
        let mut a = appearance();
        a.colors.active = [0.01, 0.02, 0.08];
        a.off_opacity_percent = 40.0;
        a.fade_in_percent = 100.0;
        let off = a.cell(0).surface_color(glam::Vec3::X);
        a.transition_to(&[true, false]);
        a.advance(0.5, 1.0);
        let blended = a.cell(0).surface_color(glam::Vec3::X);
        assert!((blended[3] - 0.7).abs() < 1e-6);
        for channel in 0..3 {
            let expected = off[channel] * 0.4 * 0.5 + a.colors.active[channel] * 0.5;
            assert!((blended[channel] * blended[3] - expected).abs() < 1e-6);
        }
    }

    #[test]
    fn normal_colour_and_off_alpha_blend_together_in_both_directions() {
        let mut a = appearance();
        a.fade_in_percent = 100.0;
        a.fade_out_percent = 100.0;
        a.off_opacity_percent = 0.0;
        let normal = glam::Vec3::X;
        assert_eq!(a.cell(0).surface_color(normal), [0.0; 4]);
        assert_eq!(a.cell(0).surface_color(-normal), [0.0; 4]);
        assert_eq!(a.cell(1).surface_color(normal), [1.0; 4]);
        a.transition_to(&[true, false]);
        a.advance(0.5, 1.0);
        for i in 0..2 {
            assert_eq!(a.cell(i).surface_color(normal), [1.0, 1.0, 1.0, 0.5]);
        }
        // Editing off opacity changes the off contribution, not the on endpoint.
        a.off_opacity_percent = 40.0;
        assert!((a.cell(0).surface_color(normal)[3] - 0.7).abs() < 1e-6);
        let before = a.cell(0).surface_color(normal);
        a.transition_to(&[false, false]);
        assert_eq!(a.cell(0).surface_color(normal), before);
        a.advance(1.0, 1.0);
        assert_eq!(a.cell(0).surface_color(normal), [1.0, 0.5, 0.5, 0.4]);
        a.reset(&[false, true]);
        assert_eq!(a.cell(1).surface_color(-normal), [1.0; 4]);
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
        a.off_opacity_percent = 25.0;
        a.mode = DisplayMode::Texture;
        assert!(!a.advance(0.5, 1.0));
        assert!(!a.advance(10.0, 1.0));
        assert_eq!(a.cell(1).color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(a.cell(1).texture_strength, 1.0);
        assert_eq!(a.cell(0).texture_strength, 0.0);
        assert_eq!(a.targets, [false, true]);
    }
}
