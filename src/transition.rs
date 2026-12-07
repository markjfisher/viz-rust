#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CurvePreset {
    Linear,
    #[default]
    Smooth,
    EaseIn,
    EaseOut,
    Kotlin,
    Custom,
}

impl CurvePreset {
    const ALL: [Self; 6] = [
        Self::Linear,
        Self::Smooth,
        Self::EaseIn,
        Self::EaseOut,
        Self::Kotlin,
        Self::Custom,
    ];
    fn name(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Smooth => "Smoothstep",
            Self::EaseIn => "Ease in",
            Self::EaseOut => "Ease out",
            Self::Kotlin => "Kotlin original",
            Self::Custom => "Custom",
        }
    }
}

/// Transition progress, not a clock-driven oscillation. Custom curves use the
/// Kotlin percentage-map model: samples every 10%, interpolated between knots.
#[derive(Clone, Debug)]
pub struct TransitionCurve {
    pub preset: CurvePreset,
    points: [f32; 11],
}

impl Default for TransitionCurve {
    fn default() -> Self {
        Self {
            preset: CurvePreset::Smooth,
            points: std::array::from_fn(|i| i as f32 / 10.0),
        }
    }
}

const KOTLIN: [f32; 11] = [
    0.0, 0.3152, 0.5087, 0.6397, 0.7342, 0.8056, 0.8614, 0.9063, 0.9431, 0.9739, 1.0,
];

impl TransitionCurve {
    pub fn sample(&self, progress: f32) -> f32 {
        let t = progress.clamp(0.0, 1.0);
        if t == 0.0 || t == 1.0 {
            return t;
        }
        match self.preset {
            CurvePreset::Linear => t,
            CurvePreset::Smooth => t * t * (3.0 - 2.0 * t),
            CurvePreset::EaseIn => t * t,
            CurvePreset::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
            CurvePreset::Kotlin | CurvePreset::Custom => {
                let points = if self.preset == CurvePreset::Kotlin {
                    &KOTLIN
                } else {
                    &self.points
                };
                let position = t * 10.0;
                let index = (position.floor() as usize).min(9);
                let fraction = position - index as f32;
                (points[index] * (1.0 - fraction) + points[index + 1] * fraction).clamp(0.0, 1.0)
            }
        }
    }

    pub fn controls(&mut self, ui: &mut egui::Ui) -> bool {
        let mut selected = self.preset;
        egui::ComboBox::from_label("Transition curve")
            .selected_text(selected.name())
            .show_ui(ui, |ui| {
                for preset in CurvePreset::ALL {
                    ui.selectable_value(&mut selected, preset, preset.name());
                }
            });
        let mut changed = selected != self.preset;
        if changed {
            if selected == CurvePreset::Custom {
                self.points = std::array::from_fn(|i| self.sample(i as f32 / 10.0));
            }
            self.preset = selected;
        }
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 90.0), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
        for i in 1..4 {
            let x = rect.left() + rect.width() * i as f32 / 4.0;
            painter.line_segment(
                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                ui.visuals().widgets.noninteractive.bg_stroke,
            );
        }
        for (off, color) in [
            (false, egui::Color32::from_rgb(70, 220, 160)),
            (true, egui::Color32::from_rgb(235, 165, 80)),
        ] {
            let points = (0..=100)
                .map(|i| {
                    let t = i as f32 / 100.0;
                    let value = self.sample(t);
                    let level = if off { 1.0 - value } else { value };
                    egui::pos2(
                        rect.left() + t * rect.width(),
                        rect.bottom() - level * rect.height(),
                    )
                })
                .collect();
            painter.add(egui::Shape::line(points, egui::Stroke::new(1.5_f32, color)));
        }
        ui.small("Time →   green: turning on · orange: turning off");
        if self.preset == CurvePreset::Custom {
            ui.collapsing("Edit curve points", |ui| {
                ui.small("0% starts at 0; 100% finishes at 1.");
                for i in 1..10 {
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut self.points[i], 0.0..=1.0)
                                .text(format!("at {}% time", i * 10)),
                        )
                        .changed();
                }
            });
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn non_monotonic_transition_runs_to_completion_for_on_and_off_cells() {
        use crate::appearance::{BinaryAppearance, CellAppearance, CellColors};
        let mut appearance = BinaryAppearance::new(
            2,
            &[false, true],
            CellColors {
                active: [1.0; 3],
                inactive: [[0.0; 3]; 2],
            },
        );
        appearance.curve = TransitionCurve {
            preset: CurvePreset::Custom,
            points: [0.0, 0.5, 1.0, 0.7, 0.3, 0.0, 0.2, 0.4, 0.6, 0.8, 1.0],
        };
        appearance.fade_in_percent = 100.0;
        appearance.fade_out_percent = 100.0;
        appearance.transition_to(&[true, false]);
        appearance.advance(0.2, 1.0);
        assert_eq!(appearance.cell(0).color[0], 1.0);
        assert_eq!(appearance.cell(1).color[0], 0.0);
        // Touching the target before the duration ends must not stop a waveform.
        appearance.advance(0.3, 1.0);
        assert_eq!(appearance.cell(0).color[0], 0.0);
        assert_eq!(appearance.cell(1).color[0], 1.0);
        appearance.advance(0.5, 1.0);
        assert_eq!(appearance.cell(0).color[0], 1.0);
        assert_eq!(appearance.cell(1).color[0], 0.0);
        assert!(!appearance.advance(1.0, 1.0));
    }
    #[test]
    fn presets_are_bounded_with_exact_endpoints() {
        for preset in CurvePreset::ALL {
            let curve = TransitionCurve {
                preset,
                ..Default::default()
            };
            assert_eq!(curve.sample(-1.0), 0.0);
            assert_eq!(curve.sample(2.0), 1.0);
            for i in 0..=100 {
                assert!((0.0..=1.0).contains(&curve.sample(i as f32 / 100.0)));
            }
        }
    }
    #[test]
    fn kotlin_and_custom_curves_interpolate_the_percentage_map() {
        let mut curve = TransitionCurve {
            preset: CurvePreset::Kotlin,
            ..Default::default()
        };
        assert!((curve.sample(0.15) - (0.3152 + 0.5087) / 2.0).abs() < 1e-6);
        assert_eq!(curve.sample(0.5), 0.8056);
        curve.preset = CurvePreset::Custom;
        curve.points[2] = 0.8;
        curve.points[3] = 0.2;
        assert!((curve.sample(0.25) - 0.5).abs() < 1e-6);
    }
}
