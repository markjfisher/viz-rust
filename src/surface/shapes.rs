use super::ParametricSurface;
use crate::path::{ClosedPath, Decoration, PathKind, PathSettings};
use anyhow::{Result, ensure};
use glam::Vec3;

const MAX_CELLS: usize = 65_536;
const MAX_COLUMNS: usize = 4096;
const MAX_ROWS: usize = 1024;
// Hexes have 18 vertices per cell per detail². This keeps the single
// vertex buffer below wgpu's default 256 MiB maximum (about 234 MiB).
const MAX_CELL_DETAIL: usize = 262_144;

fn max_detail(columns: usize, rows: usize) -> u32 {
    (1..=6)
        .rev()
        .find(|&detail| columns * rows * detail as usize * detail as usize <= MAX_CELL_DETAIL)
        .unwrap_or(1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SurfaceKind {
    #[default]
    Torus,
    Plane,
    Trefoil,
    TorusKnot,
    DecoratedKnot,
    Epitrochoid,
    ThreeFactor,
}

impl SurfaceKind {
    pub const ALL: [Self; 7] = [
        Self::Torus,
        Self::Plane,
        Self::Trefoil,
        Self::TorusKnot,
        Self::DecoratedKnot,
        Self::Epitrochoid,
        Self::ThreeFactor,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Torus => "Torus",
            Self::Plane => "Plane",
            Self::Trefoil => "Trefoil",
            Self::TorusKnot => "Torus knot",
            Self::DecoratedKnot => "Decorated knot",
            Self::Epitrochoid => "Epitrochoid",
            Self::ThreeFactor => "Three-factor path",
        }
    }
    fn path_kind(self) -> Option<PathKind> {
        match self {
            Self::Trefoil => Some(PathKind::Trefoil),
            Self::TorusKnot => Some(PathKind::TorusKnot),
            Self::DecoratedKnot => Some(PathKind::Decorated),
            Self::Epitrochoid => Some(PathKind::Epitrochoid),
            Self::ThreeFactor => Some(PathKind::ThreeFactor),
            _ => None,
        }
    }
}

/// Typed parameters, independent of board topology and simulation state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceSettings {
    pub kind: SurfaceKind,
    pub path: PathSettings,
    pub tube_radius: f32,
    pub major_radius: f32,
    pub plane_width: f32,
    pub plane_height: f32,
    pub detail: u32,
    pub columns: usize,
    pub rows: usize,
}

impl SurfaceSettings {
    pub fn new(kind: SurfaceKind) -> Self {
        Self {
            kind,
            columns: match kind {
                SurfaceKind::Plane | SurfaceKind::Torus => 80,
                SurfaceKind::Trefoil => 192,
                SurfaceKind::TorusKnot => 384,
                _ => 320,
            },
            rows: match kind {
                SurfaceKind::Plane | SurfaceKind::Torus => 40,
                SurfaceKind::Trefoil => 16,
                _ => 12,
            },
            path: PathSettings::new(kind.path_kind().unwrap_or(PathKind::Trefoil)),
            tube_radius: match kind {
                SurfaceKind::Torus => 1.4,
                SurfaceKind::Trefoil => 0.3,
                _ => 0.15,
            },
            major_radius: 3.8,
            plane_width: 12.0,
            plane_height: 8.0,
            detail: match kind {
                SurfaceKind::Torus | SurfaceKind::Plane => 1,
                SurfaceKind::Trefoil => 2,
                SurfaceKind::Epitrochoid | SurfaceKind::ThreeFactor => 3,
                SurfaceKind::TorusKnot | SurfaceKind::DecoratedKnot => 4,
            },
        }
    }
    fn prepare(&self) -> Result<Option<ClosedPath>> {
        ensure!(
            (4..=MAX_COLUMNS).contains(&self.columns)
                && (4..=MAX_ROWS).contains(&self.rows)
                && self.columns.is_multiple_of(2)
                && self.rows.is_multiple_of(2)
                && self.columns * self.rows <= MAX_CELLS,
            "Use even cell counts: X 4–4096, Y 4–1024, at most 65536 cells"
        );
        ensure!(
            (1..=max_detail(self.columns, self.rows)).contains(&self.detail),
            "Mesh detail is too high for this cell count; lower detail to fit the mesh buffer"
        );
        ensure!(
            self.tube_radius.is_finite() && self.tube_radius > 0.0,
            "Tube radius must be positive"
        );
        match self.kind {
            SurfaceKind::Plane => {
                ensure!(
                    self.plane_width.is_finite()
                        && self.plane_height.is_finite()
                        && self.plane_width > 0.0
                        && self.plane_height > 0.0,
                    "Plane dimensions must be positive"
                );
                Ok(None)
            }
            SurfaceKind::Torus => {
                ensure!(
                    self.major_radius.is_finite() && self.major_radius > self.tube_radius,
                    "Major radius must exceed tube radius"
                );
                Ok(None)
            }
            kind => {
                ensure!(
                    Some(self.path.kind) == kind.path_kind(),
                    "Path type does not match surface type"
                );
                self.path.validate()?;
                Ok(Some(ClosedPath::new(&self.path)?))
            }
        }
    }
}

pub struct Surface {
    settings: SurfaceSettings,
    draft: SurfaceSettings,
    path: Option<ClosedPath>,
    error: Option<String>,
    revision: u64,
}

impl Default for Surface {
    fn default() -> Self {
        Self::new(SurfaceKind::Torus)
    }
}

impl Surface {
    pub fn new(kind: SurfaceKind) -> Self {
        let settings = SurfaceSettings::new(kind);
        let path = settings
            .prepare()
            .expect("Built-in surface defaults are valid");
        Self {
            settings,
            draft: settings,
            path,
            error: None,
            revision: 0,
        }
    }
    pub fn select(&mut self, kind: SurfaceKind) {
        self.apply(SurfaceSettings::new(kind))
            .expect("Built-in surface defaults are valid");
    }
    pub fn apply(&mut self, settings: SurfaceSettings) -> Result<()> {
        // Prepare before committing so invalid parameters leave the displayed
        // surface, simulator and mesh revision intact.
        let path = settings.prepare()?;
        self.settings = settings;
        self.draft = settings;
        self.path = path;
        self.error = None;
        self.revision += 1;
        Ok(())
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn settings(&self) -> SurfaceSettings {
        self.settings
    }
    /// The same centreline and transported normal used to sweep the mesh.
    pub fn camera_frame(&self, u: f32) -> Option<crate::path::PathFrame> {
        if let Some(path) = &self.path {
            return Some(path.sample(u));
        }
        if self.settings.kind == SurfaceKind::Torus {
            let (sin, cos) = (u * std::f32::consts::TAU).sin_cos();
            return Some(crate::path::PathFrame {
                center: Vec3::new(cos, 0.0, sin) * self.settings.major_radius,
                tangent: Vec3::new(-sin, 0.0, cos),
                normal: Vec3::Y,
            });
        }
        None
    }

    pub fn bounding_radius(&self) -> f32 {
        match self.settings.kind {
            SurfaceKind::Plane => 0.5 * self.settings.plane_width.hypot(self.settings.plane_height),
            SurfaceKind::Torus => self.settings.major_radius + self.settings.tube_radius,
            _ => self.path.as_ref().unwrap().bounding_radius + self.settings.tube_radius,
        }
    }

    pub fn controls(&mut self, ui: &mut egui::Ui) -> bool {
        let before = self.draft;
        let mut selected = self.draft.kind;
        egui::ComboBox::from_label("Surface")
            .selected_text(selected.name())
            .show_ui(ui, |ui| {
                for kind in SurfaceKind::ALL {
                    ui.selectable_value(&mut selected, kind, kind.name());
                }
            });
        if selected != self.draft.kind {
            self.draft = SurfaceSettings::new(selected);
        }
        ui.collapsing("Surface parameters", |ui| {
            match self.draft.kind {
                SurfaceKind::Plane => {
                    ui.add(
                        egui::Slider::new(&mut self.draft.plane_width, 2.0..=30.0).text("width"),
                    );
                    ui.add(
                        egui::Slider::new(&mut self.draft.plane_height, 2.0..=30.0).text("height"),
                    );
                }
                SurfaceKind::Torus => {
                    ui.add(
                        egui::Slider::new(&mut self.draft.major_radius, 2.5..=8.0)
                            .text("major radius"),
                    );
                    ui.add(
                        egui::Slider::new(&mut self.draft.tube_radius, 0.1..=2.0)
                            .text("tube radius"),
                    );
                }
                kind => {
                    if kind == SurfaceKind::TorusKnot {
                        ui.horizontal(|ui| {
                            for (p, q) in [(3, 7), (11, 17)] {
                                if ui.button(format!("Knot {p}/{q}")).clicked() {
                                    self.draft = SurfaceSettings::new(SurfaceKind::TorusKnot);
                                    self.draft.path.p = p;
                                    self.draft.path.q = q;
                                    self.draft.path.scale = 5.0;
                                    self.draft.detail = if p > 3 { 4 } else { 2 };
                                    self.draft.tube_radius = if p > 3 { 0.08 } else { 0.15 };
                                }
                            }
                        });
                        ui.add(egui::Slider::new(&mut self.draft.path.p, 1..=17).text("p"));
                        ui.add(egui::Slider::new(&mut self.draft.path.q, 1..=23).text("q"));
                        ui.add(
                            egui::Slider::new(&mut self.draft.path.major, 0.5..=3.0)
                                .text("path major radius"),
                        );
                        ui.add(
                            egui::Slider::new(&mut self.draft.path.minor, 0.05..=1.5)
                                .text("path minor radius"),
                        );
                    }
                    if kind == SurfaceKind::DecoratedKnot {
                        egui::ComboBox::from_label("Decoration")
                            .selected_text(self.draft.path.decoration.name())
                            .show_ui(ui, |ui| {
                                for decoration in Decoration::ALL {
                                    ui.selectable_value(
                                        &mut self.draft.path.decoration,
                                        decoration,
                                        decoration.name(),
                                    );
                                }
                            });
                    }
                    if matches!(kind, SurfaceKind::Epitrochoid | SurfaceKind::ThreeFactor) {
                        let max = if kind == SurfaceKind::Epitrochoid {
                            8
                        } else {
                            12
                        };
                        ui.add(egui::Slider::new(&mut self.draft.path.a, 1..=max).text("a"));
                        ui.add(egui::Slider::new(&mut self.draft.path.b, 1..=max).text("b"));
                        if kind == SurfaceKind::Epitrochoid {
                            ui.add(
                                egui::Slider::new(&mut self.draft.path.c, 0.1..=8.0)
                                    .text("pen offset c"),
                            );
                        } else {
                            ui.add(
                                egui::Slider::new(&mut self.draft.path.frequency_c, 1..=12)
                                    .text("c"),
                            );
                        }
                    }
                    ui.add(
                        egui::Slider::new(&mut self.draft.path.scale, 0.25..=8.0)
                            .text("path scale"),
                    );
                    ui.add(
                        egui::Slider::new(&mut self.draft.tube_radius, 0.02..=0.8)
                            .text("tube radius"),
                    );
                    ui.small("Large tube radii can overlap at tight bends.");
                }
            }
            // Keep every slider position valid for both hex orientations and
            // within the cell budget, so dragging applies immediately.
            let max_columns = (MAX_CELLS / self.draft.rows).min(MAX_COLUMNS) / 2 * 2;
            ui.add(
                egui::Slider::new(&mut self.draft.columns, 4..=max_columns)
                    .step_by(2.0)
                    .text("Cells X"),
            );
            let max_rows = (MAX_CELLS / self.draft.columns).min(MAX_ROWS) / 2 * 2;
            ui.add(
                egui::Slider::new(&mut self.draft.rows, 4..=max_rows)
                    .step_by(2.0)
                    .text("Cells Y"),
            );
            ui.small("X follows the path; Y wraps around the tube. Sliders step by 2.");
            ui.small("Changing cell counts restarts the seed; maximum 65,536 cells.");
            let detail_limit = max_detail(self.draft.columns, self.draft.rows);
            self.draft.detail = self.draft.detail.min(detail_limit);
            ui.add(egui::Slider::new(&mut self.draft.detail, 1..=detail_limit).text("mesh detail"));
            if detail_limit < 6 {
                ui.small(format!(
                    "Detail limited to {detail_limit} at this cell count to fit the mesh buffer."
                ));
            }
            ui.small("Detail smooths each cell; it does not add simulation cells.");
            if ui.button("Reset surface parameters").clicked() {
                self.draft = SurfaceSettings::new(self.draft.kind);
            }
        });
        let mut changed = false;
        if self.draft != before {
            match self.apply(self.draft) {
                Ok(()) => changed = true,
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        if let Some(error) = &self.error {
            ui.colored_label(egui::Color32::YELLOW, error);
            ui.small("Showing the previous valid surface until parameters are valid.");
        }
        changed
    }
}

impl ParametricSurface for Surface {
    fn subdivisions(&self) -> u32 {
        self.settings.detail
    }
    fn sample(&self, u: f32, v: f32) -> (Vec3, Vec3) {
        let s = self.settings;
        match s.kind {
            SurfaceKind::Plane => (
                Vec3::new((u - 0.5) * s.plane_width, 0.0, (v - 0.5) * s.plane_height),
                Vec3::Y,
            ),
            SurfaceKind::Torus => {
                let (su, cu) = (u * std::f32::consts::TAU).sin_cos();
                let (sv, cv) = (v * std::f32::consts::TAU).sin_cos();
                let r = s.major_radius + s.tube_radius * cv;
                (
                    Vec3::new(r * cu, s.tube_radius * sv, r * su),
                    Vec3::new(cv * cu, sv, cv * su),
                )
            }
            _ => {
                let frame = self.path.as_ref().unwrap().sample(u);
                let (sin, cos) = (v * std::f32::consts::TAU).sin_cos();
                let normal =
                    (frame.normal * cos + frame.tangent.cross(frame.normal) * sin).normalize();
                (frame.center + s.tube_radius * normal, normal)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn larger_boards_fit_buffer_with_bounded_detail() {
        let mut surface = Surface::default();
        for (columns, rows) in [(4096, 16), (64, 1024), (2048, 32)] {
            let mut settings = surface.settings();
            settings.columns = columns;
            settings.rows = rows;
            settings.detail = max_detail(columns, rows);
            assert_eq!(settings.detail, 2);
            surface.apply(settings).unwrap();
            let bytes = columns
                * rows
                * 18
                * settings.detail.pow(2) as usize
                * std::mem::size_of::<super::super::Vertex>();
            assert!(bytes <= 256 * 1024 * 1024);
            settings.detail += 1;
            assert!(surface.apply(settings).is_err());
        }
    }

    #[test]
    fn all_defaults_and_decorations_are_periodic_and_finite() {
        for kind in SurfaceKind::ALL {
            let mut surface = Surface::new(kind);
            for decoration in Decoration::ALL {
                let mut settings = surface.settings;
                settings.path.decoration = decoration;
                surface.apply(settings).unwrap();
                for i in 0..100 {
                    let u = i as f32 / 100.0;
                    let (point, normal) = surface.sample(u, u);
                    assert!(point.is_finite() && normal.is_finite());
                    assert!((normal.length() - 1.0).abs() < 1e-5);
                    if kind != SurfaceKind::Plane {
                        assert!(surface.sample(0.0, u).0.distance(surface.sample(1.0, u).0) < 1e-5);
                        assert!(surface.sample(u, 0.0).0.distance(surface.sample(u, 1.0).0) < 1e-5);
                        assert!(surface.sample(0.0, u).1.dot(surface.sample(1.0, u).1) > 0.9999);
                    }
                }
            }
        }
    }
    #[test]
    fn invalid_dimensions_do_not_replace_surface() {
        let mut surface = Surface::default();
        let original = surface.settings();
        for (columns, rows) in [(0, 40), (81, 40), (80, 41), (4098, 4), (1024, 256)] {
            let mut invalid = original;
            invalid.columns = columns;
            invalid.rows = rows;
            assert!(surface.apply(invalid).is_err());
            assert_eq!(surface.settings(), original);
        }
    }

    #[test]
    fn invalid_edit_preserves_previous_surface() {
        let mut surface = Surface::new(SurfaceKind::TorusKnot);
        let before = surface.sample(0.2, 0.3);
        let mut invalid = surface.settings;
        invalid.path.p = 3;
        invalid.path.q = 6;
        assert!(surface.apply(invalid).is_err());
        assert_eq!(surface.sample(0.2, 0.3), before);
        assert_eq!(surface.revision(), 0);
    }
}
