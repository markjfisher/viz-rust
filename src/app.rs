use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Instant,
};

use egui_wgpu::wgpu::SurfaceError;
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorGrabMode, Window, WindowId},
};

use crate::{
    board::hex::HexOrientation,
    camera::Camera,
    renderer::Renderer,
    simulation::{Playback, Simulation},
    simulations::SimulationKind,
    surface::{self, Surface, SurfaceKind},
};

pub struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    camera: Camera,
    camera_path: crate::camera_path::CameraPath,
    keys: HashSet<KeyCode>,
    captured: bool,
    controls_visible: bool,
    simulation: Box<dyn Simulation>,
    simulation_kind: SimulationKind,
    saved_simulations: HashMap<SimulationKind, Box<dyn Simulation>>,
    surface: Surface,
    playback: Playback,
    mesh_dirty: bool,
    mesh_cache: surface::MeshCache,
    last_frame: Instant,
    frame_time: f32,
    rendered_frames: u64,
    smoke_test: bool,
    pub error: Option<anyhow::Error>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            window: None,
            renderer: None,
            camera: Camera::default(),
            camera_path: Default::default(),
            keys: HashSet::new(),
            captured: false,
            controls_visible: true,
            simulation: SimulationKind::default().create(),
            simulation_kind: SimulationKind::default(),
            saved_simulations: HashMap::new(),
            surface: Surface::default(),
            playback: Playback::default(),
            mesh_dirty: true,
            mesh_cache: Default::default(),
            last_frame: Instant::now(),
            frame_time: 1.0 / 60.0,
            rendered_frames: 0,
            smoke_test: std::env::args().any(|arg| arg == "--smoke-test"),
            error: None,
        }
    }
}

impl App {
    fn sync_surface_dimensions(&mut self) {
        let settings = self.surface.settings();
        if self.simulation.resize(settings.columns, settings.rows) {
            self.playback.clear_pending();
            self.mesh_dirty = true;
        }
    }

    fn select_hex_orientation(&mut self, orientation: HexOrientation) {
        if self.simulation.set_hex_orientation(orientation) {
            self.playback.clear_pending();
            self.mesh_dirty = true;
        }
    }

    fn select_simulation(&mut self, kind: SimulationKind) {
        let mut next = self
            .saved_simulations
            .remove(&kind)
            .unwrap_or_else(|| kind.create());
        next.reset();
        let previous = std::mem::replace(&mut self.simulation, next);
        self.saved_simulations
            .insert(self.simulation_kind, previous);
        self.simulation_kind = kind;
        self.camera_path.stop();
        self.sync_surface_dimensions();
        if self.simulation.board().is_none() {
            self.camera = Camera::default();
            self.camera
                .frame_surface(self.simulation.scene_radius(), 1.6);
        }
        self.playback.clear_pending();
        self.mesh_dirty = true;
    }

    fn capture(&mut self, capture: bool) {
        let Some(window) = &self.window else {
            return;
        };
        self.keys.clear();
        if capture {
            self.camera_path.stop();
            self.camera.free_flight();
            let result = window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
            if let Err(error) = result {
                log::warn!("Cannot capture mouse: {error}");
                return;
            }
        } else {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
        }
        window.set_cursor_visible(!capture);
        self.captured = capture;
    }

    fn controls(&mut self, ctx: &egui::Context) {
        if self.controls_visible {
            egui::Window::new("Simulation controls")
                .enabled(!self.captured)
                .default_pos([16.0, 16.0])
                .default_width(265.0)
                .default_height(640.0)
                .resizable(true)
                .vscroll(true)
                .show(ctx, |ui| {
                    let mut selected = self.simulation_kind;
                    egui::ComboBox::from_label("Simulator")
                        .selected_text(selected.name())
                        .show_ui(ui, |ui| {
                            for kind in SimulationKind::ALL {
                                ui.selectable_value(&mut selected, kind, kind.name());
                            }
                        });
                    if selected != self.simulation_kind {
                        self.select_simulation(selected);
                    }
                    ui.heading(self.simulation.name());
                    ui.label(self.simulation.description());
                    if let Some(board) = self.simulation.board() {
                        ui.label(format!("Required geometry: {}", board.geometry().name()));
                    } else {
                        ui.label("Free-space 3D trajectories");
                    }
                    if self.simulation_kind == SimulationKind::HexFloor {
                        ui.small("Published example seed · white shows active (black) tiles");
                    }
                    if let Some(board) = self.simulation.board().and_then(|board| board.as_hex()) {
                        let mut orientation = board.orientation();
                        ui.horizontal(|ui| {
                            ui.label("Hex orientation");
                            for (value, label) in [
                                (HexOrientation::Pointy, "Pointy"),
                                (HexOrientation::Flat, "Flat"),
                            ] {
                                ui.add_enabled_ui(board.supports_orientation(value), |ui| {
                                    ui.selectable_value(&mut orientation, value, label);
                                });
                            }
                        });
                        self.select_hex_orientation(orientation);
                        ui.small("Changing orientation restarts the seed.");
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui
                            .button(if self.playback.paused {
                                "▶ Play"
                            } else {
                                "⏸ Pause"
                            })
                            .clicked()
                        {
                            self.playback.paused = !self.playback.paused;
                            self.playback.clear_pending();
                        }
                        if ui.button("Step").clicked() {
                            self.playback.paused = true;
                            self.playback.clear_pending();
                            self.simulation.step();
                            self.mesh_dirty = true;
                        }
                        if ui.button("Reset").clicked() {
                            self.simulation.reset();
                            self.playback.clear_pending();
                            self.mesh_dirty = true;
                        }
                    });
                    let mut speed_position =
                        Playback::slider_from_rate(self.playback.steps_per_second);
                    if ui
                        .add(
                            egui::Slider::new(&mut speed_position, 0.0..=48.0)
                                .step_by(1.0)
                                .custom_formatter(|position, _| {
                                    format!("{:.1}", Playback::rate_from_slider(position))
                                })
                                .custom_parser(|text| {
                                    text.parse::<f32>()
                                        .ok()
                                        .filter(|v| v.is_finite())
                                        .map(Playback::slider_from_rate)
                                })
                                .text(if self.simulation.board().is_some() {
                                    "steps / second"
                                } else {
                                    "simulation speed"
                                }),
                        )
                        .changed()
                    {
                        let speed = Playback::rate_from_slider(speed_position);
                        if speed != self.playback.steps_per_second {
                            self.playback.steps_per_second = speed;
                            self.playback.clear_pending();
                        }
                    }
                    ui.small("0–2 in 0.1 steps; then whole steps. 0 stops new generations.");
                    if let Some(board) = self.simulation.board() {
                        let alive = self.simulation.cells().iter().filter(|&&cell| cell).count();
                        let (width, height) = board.dimensions();
                        ui.label(format!(
                            "Generation {} · {alive} {}",
                            self.simulation.generation(),
                            self.simulation.active_label()
                        ));
                        ui.label(format!("{width} × {height} cells · wrapping edges"));
                        ui.separator();
                        self.mesh_dirty |= self.surface.controls(ui);
                    } else {
                        self.mesh_dirty |= self.simulation.scene_controls(ui);
                    }
                    if ui.button("Fit camera to scene").clicked() {
                        self.camera_path.stop();
                        let aspect = self.window.as_ref().map_or(1.6, |w| {
                            let size = w.inner_size();
                            size.width as f32 / size.height.max(1) as f32
                        });
                        self.camera.frame_surface(
                            if self.simulation.board().is_some() {
                                self.surface.bounding_radius()
                            } else {
                                self.simulation.scene_radius()
                            },
                            aspect,
                        );
                    }
                    ui.separator();
                    if let Some(appearance) = self.simulation.appearance_mut() {
                        egui::CollapsingHeader::new("Cell appearance")
                            .default_open(true)
                            .show(ui, |ui| {
                                self.mesh_dirty |= appearance.controls(ui);
                            });
                    }
                    ui.separator();
                    ui.collapsing("Camera paths", |ui| {
                        self.camera_path.controls(
                            ui,
                            if self.simulation.board().is_some() {
                                Some(&self.surface)
                            } else {
                                None
                            },
                            &mut self.camera,
                        );
                    });
                    ui.collapsing("Camera settings", |ui| {
                        ui.add(
                            egui::Slider::new(&mut self.camera.fov_degrees, 10.0..=175.0)
                                .text("vertical FOV")
                                .suffix("°"),
                        );
                        ui.small("Wide angles stretch the edges. Default: 55°.");
                        ui.add(
                            egui::Slider::new(&mut self.camera.speed, 0.5..=20.0).text("fly speed"),
                        );
                        ui.add(
                            egui::Slider::new(&mut self.camera.sensitivity, 0.0005..=0.008)
                                .text("mouse sensitivity")
                                .fixed_decimals(4),
                        );
                    });
                    if ui.button("Reset camera (R)").clicked() {
                        self.camera_path.stop();
                        self.camera = Camera::default();
                    }
                    ui.separator();
                    ui.label("Click the scene to capture the mouse");
                    ui.label("W A S D   fly / strafe");
                    ui.label("Mouse     look around");
                    ui.label("Q / E       down / up");
                    ui.label("Shift        move faster");
                    ui.label("Space      pause / play");
                    ui.label("N              single step");
                    ui.label("Esc          release mouse");
                    ui.label("` / ~        show / hide controls");
                    ui.separator();
                    ui.small(format!(
                        "{:.0} FPS · {:.1} ms",
                        1.0 / self.frame_time,
                        self.frame_time * 1000.0
                    ));
                    if let Some(renderer) = &self.renderer {
                        ui.small(&renderer.adapter_name);
                    }
                });
        }
        self.sync_surface_dimensions();
        egui::Area::new("navigation_status".into())
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -18.0])
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(if self.captured {
                        "FLYING  ·  Esc to release mouse  ·  ` / ~ controls"
                    } else {
                        "Click scene to explore  ·  WASD + mouse  ·  ` / ~ controls"
                    });
                });
            });
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().min(0.1);
        self.last_frame = now;
        let window = self.window.as_ref().unwrap().clone();
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 || window.is_minimized() == Some(true) {
            return;
        }
        self.frame_time = self.frame_time * 0.95 + dt.max(0.0001) * 0.05;
        if self.captured {
            self.camera.update(&self.keys, dt);
        }

        let renderer = self.renderer.as_mut().unwrap();
        let input = renderer.gui.take_egui_input(&window);
        let ctx = renderer.gui.egui_ctx().clone();
        let output = ctx.run(input, |ctx| self.controls(ctx));
        self.camera_path.update(
            dt,
            if self.simulation.board().is_some() {
                Some(&self.surface)
            } else {
                None
            },
            &mut self.camera,
        );
        self.mesh_dirty |= self.playback.advance(dt, self.simulation.as_mut());
        let renderer = self.renderer.as_mut().unwrap();
        if self.mesh_dirty {
            let mut scene_vertices;
            let vertices = if let (Some(board), Some(appearance)) =
                (self.simulation.board(), self.simulation.appearance())
            {
                self.mesh_cache.update(&self.surface, board, appearance)
            } else {
                scene_vertices = self.simulation.scene_mesh();
                scene_vertices.as_mut_slice()
            };
            if self.smoke_test {
                // Exercise opaque, invisible and blended GPU paths, including
                // texture sampling, without changing normal simulator defaults.
                let opacity = match self.rendered_frames {
                    30..60 => 0.45,
                    60..90 => 0.0,
                    90..150 => 0.55,
                    _ => 1.0,
                };
                for vertex in vertices.iter_mut() {
                    vertex.color[3] = opacity;
                    if (90..150).contains(&self.rendered_frames) {
                        vertex.texture_strength = 1.0;
                    }
                }
            }
            renderer.set_mesh(vertices);
            self.mesh_dirty = false;
        }
        match renderer.render(&window, &self.camera, output) {
            Ok(()) => {
                self.rendered_frames += 1;
                if self.smoke_test && self.rendered_frames >= 720 {
                    println!(
                        "Smoke test: all surfaces, board layouts, and free-space Lorenz (720 frames) on {}",
                        renderer.adapter_name
                    );
                    event_loop.exit();
                }
            }
            Err(SurfaceError::Lost | SurfaceError::Outdated) => renderer.resize(size),
            Err(SurfaceError::OutOfMemory) => {
                self.error = Some(anyhow::anyhow!("Graphics device ran out of memory"));
                event_loop.exit();
            }
            Err(error) => log::warn!("Skipping frame: {error}"),
        }
        // Exercise live simulator changes, buffer growth/shrinkage and both
        // parameterizations, using the same selection path as the controls.
        if self.smoke_test
            && self.rendered_frames >= 180
            && self.rendered_frames < 600
            && (self.rendered_frames - 180).is_multiple_of(20)
        {
            let stage = (self.rendered_frames - 180) / 20;
            let layout = stage % 3;
            let surface = SurfaceKind::ALL[(stage / 3) as usize];
            if layout == 0 {
                self.select_simulation(SimulationKind::Life);
            } else {
                self.select_simulation(SimulationKind::HexFloor);
                self.select_hex_orientation(if layout == 1 {
                    HexOrientation::Pointy
                } else {
                    HexOrientation::Flat
                });
            }
            self.surface.select(surface);
            self.camera_path.stop();
            if self.surface.camera_frame(0.0).is_some() {
                self.camera_path.progress = 0.0;
                self.camera_path.duration = 10.0;
                self.camera_path.play();
            }
            if stage == 20 {
                let mut settings = self.surface.settings();
                settings.columns = 2048;
                settings.rows = 32;
                settings.detail = 2;
                self.surface
                    .apply(settings)
                    .expect("Large smoke board fits mesh budget");
                println!("Smoke large board: 65,536 flat hexes at detail 2");
            }
            self.camera.frame_surface(
                self.surface.bounding_radius(),
                size.width as f32 / size.height as f32,
            );
            self.mesh_dirty = true;
            println!("Smoke surface: {} / layout {layout}", surface.name());
        }
        if self.smoke_test {
            match self.rendered_frames {
                600 => {
                    self.select_simulation(SimulationKind::Lorenz);
                    self.playback.paused = false;
                    self.playback.steps_per_second = 6.0;
                    println!("Smoke Lorenz: free-space trajectories");
                }
                660 => {
                    self.playback.paused = true;
                    self.simulation.step();
                    self.mesh_dirty = true;
                }
                680 => {
                    self.simulation.reset();
                    self.playback.paused = false;
                    self.mesh_dirty = true;
                }
                30 => self.select_simulation(SimulationKind::HexFloor),
                60 => {
                    self.surface.select(SurfaceKind::Plane);
                    self.mesh_dirty = true;
                }
                90 => self.select_hex_orientation(HexOrientation::Flat),
                120 => {
                    self.surface.select(SurfaceKind::Torus);
                    self.mesh_dirty = true;
                }
                150 => {
                    self.select_simulation(SimulationKind::Life);
                    self.surface.select(SurfaceKind::Plane);
                }
                _ => {}
            }
        }
    }
}

impl ApplicationHandler for App {
    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.capture(false);
        // egui's Wayland clipboard worker borrows the event loop's display.
        // Join/drop it before run_app destroys that display connection.
        self.renderer.take();
        self.window.take();
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let result = (|| -> anyhow::Result<()> {
            let window = Arc::new(
                event_loop.create_window(
                    Window::default_attributes()
                        .with_title("viz-rust · Parametric playground")
                        .with_inner_size(LogicalSize::new(1440, 900)),
                )?,
            );
            self.renderer = Some(pollster::block_on(Renderer::new(window.clone()))?);
            self.window = Some(window);
            self.last_frame = Instant::now();
            Ok(())
        })();
        if let Err(error) = result {
            self.error = Some(error);
            event_loop.exit();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = &self.window else {
            return;
        };
        if id != window.id() {
            return;
        }
        // Global console-style shortcut: handle before egui so it works during
        // text editing and captured flight, without inserting a backtick.
        if let WindowEvent::KeyboardInput { event, .. } = &event
            && event.physical_key == PhysicalKey::Code(KeyCode::Backquote)
        {
            if event.state == ElementState::Pressed && !event.repeat {
                self.controls_visible = !self.controls_visible;
                if self.controls_visible {
                    self.capture(false);
                }
            }
            return;
        }
        let renderer = self.renderer.as_mut().unwrap();
        // Camera capture owns pointer/keyboard events until Escape releases it.
        // Keep egui's button/modifier state in sync even during capture. Its
        // controls are disabled while flying, so a release cannot get stuck.
        let response = renderer.gui.on_window_event(window, &event);
        let consumed = !self.captured && response.consumed;
        match event {
            WindowEvent::CloseRequested => {
                self.capture(false);
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                renderer.resize(size);
                window.request_redraw();
            }
            WindowEvent::Focused(false) => self.capture(false),
            WindowEvent::RedrawRequested => self.redraw(event_loop),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } if !consumed && !self.captured => self.capture(true),
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(key) = event.physical_key else {
                    return;
                };
                if event.state == ElementState::Released {
                    self.keys.remove(&key);
                    return;
                }
                if key == KeyCode::Escape {
                    self.capture(false);
                    return;
                }
                if consumed || !self.captured {
                    return;
                }
                self.keys.insert(key);
                if event.repeat {
                    return;
                }
                match key {
                    KeyCode::Space => {
                        self.playback.paused = !self.playback.paused;
                        self.playback.clear_pending();
                    }
                    KeyCode::KeyN => {
                        self.playback.paused = true;
                        self.playback.clear_pending();
                        self.simulation.step();
                        self.mesh_dirty = true;
                    }
                    KeyCode::KeyR => {
                        self.camera_path.stop();
                        self.camera = Camera::default();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if self.captured
            && let DeviceEvent::MouseMotion { delta: (dx, dy) } = event
        {
            self.camera.look(dx, dy);
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::CellGeometry;

    #[test]
    fn free_space_scene_switches_without_a_dummy_board_or_surface_controls() {
        let mut app = App::default();
        app.select_simulation(SimulationKind::Lorenz);
        assert!(app.simulation.board().is_none());
        assert!(app.simulation.appearance().is_none());
        let before = app.simulation.generation();
        app.surface.select(SurfaceKind::Trefoil);
        app.sync_surface_dimensions();
        assert_eq!(app.simulation.generation(), before);
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| app.controls(ctx));
        assert!(!app.simulation.scene_mesh().is_empty());
        app.select_simulation(SimulationKind::HexFloor);
        assert_eq!(
            app.simulation.board().unwrap().geometry(),
            CellGeometry::Hex
        );
        assert_eq!(app.simulation.board().unwrap().dimensions(), (192, 16));
        app.select_simulation(SimulationKind::Lorenz);
        assert_eq!(app.simulation.generation(), before);
    }

    #[test]
    fn idle_speed_controls_do_not_reset_fractional_playback() {
        let mut app = App::default();
        let ctx = egui::Context::default();
        // Cross into the fractional range, then leave the slider untouched.
        app.playback.steps_per_second = 4.0;
        let _ = ctx.run(Default::default(), |ctx| app.controls(ctx));
        app.playback.steps_per_second = 1.3;
        for _ in 0..120 {
            let _ = ctx.run(Default::default(), |ctx| app.controls(ctx));
            app.playback.advance(1.0 / 60.0, app.simulation.as_mut());
        }
        assert_eq!(app.simulation.generation(), 2);
        assert_eq!(app.playback.steps_per_second, 1.3);
        assert!(!app.playback.paused);
    }

    #[test]
    fn surface_dimensions_resize_active_and_cached_simulators() {
        let mut app = App::default();
        app.playback.paused = true;
        for surface in SurfaceKind::ALL {
            app.surface.select(surface);
            let settings = app.surface.settings();
            for simulator in SimulationKind::GRID {
                app.select_simulation(simulator);
                for orientation in [HexOrientation::Pointy, HexOrientation::Flat] {
                    app.select_hex_orientation(orientation);
                    assert_eq!(
                        app.simulation.board().unwrap().dimensions(),
                        (settings.columns, settings.rows)
                    );
                    assert_eq!(
                        app.simulation.cells().len(),
                        settings.columns * settings.rows
                    );
                    app.simulation.step();
                    let cells = app.simulation.cells().to_vec();
                    app.sync_surface_dimensions();
                    assert_eq!(app.simulation.generation(), 1);
                    assert_eq!(app.simulation.cells(), cells);
                    // Resizing restarts and clears pending ticks, while ordinary shape edits do not.
                    let mut resized = app.surface.settings();
                    resized.columns += 2;
                    app.surface.apply(resized).unwrap();
                    app.sync_surface_dimensions();
                    assert_eq!(app.simulation.generation(), 0);
                    app.simulation.step();
                    for i in 0..app.simulation.cells().len() {
                        assert!(
                            app.simulation
                                .appearance()
                                .unwrap()
                                .cell(i)
                                .color
                                .iter()
                                .all(|c| c.is_finite())
                        );
                    }
                    app.surface.apply(settings).unwrap();
                    app.sync_surface_dimensions();
                }
                assert!(app.playback.paused);
            }
        }
    }

    #[test]
    fn selecting_simulator_changes_required_geometry_and_clears_pending_steps() {
        let mut app = App::default();
        app.playback.advance(0.1, app.simulation.as_mut());
        app.mesh_dirty = false;
        app.select_simulation(SimulationKind::HexFloor);
        assert_eq!(
            app.simulation.board().unwrap().geometry(),
            CellGeometry::Hex
        );
        assert_eq!(
            app.simulation.cells().iter().filter(|&&cell| cell).count(),
            10
        );
        assert!(app.mesh_dirty);
        app.playback.advance(0.1, app.simulation.as_mut());
        assert_eq!(app.simulation.generation(), 0);
        app.playback.paused = true;
        app.select_simulation(SimulationKind::Life);
        assert_eq!(
            app.simulation.board().unwrap().geometry(),
            CellGeometry::Square
        );
        assert!(app.playback.paused);
    }
}
