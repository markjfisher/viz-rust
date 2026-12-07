# viz-rust

A 3D visualizer in Rust, loosely based on the Kotlin version embedded within my AoC solutions.

Goals:
- Use wgpu, winit, egui, and take advantage of their features such as WebGPU/WebAssembly etc.
- Create a flexible 3d engine that can visualize over any parametric surface while it renders at a controllable pace
- Camera and recording facilities
- Allow dynamic control of parameters via clean popup dialogs
- Mouse movement control within the 3D world and other interactions
- Loading of different simulations
- Ability to easily define "game" or simulation being visualised

## Running the first version

```sh
cargo run --release
```

Requires a current stable Rust toolchain (tested with 1.98.1) and a desktop with
a working Vulkan, Metal, or DX12 graphics driver.
Linux builds support Wayland and X11. The first build compiles the graphics stack
and may take a few minutes. `Cargo.lock` pins the resolved application dependencies.

The demo runs Conway's Life on an 80 × 40 wrapping square grid mapped onto a
parametric torus. Live cells are mint green; dead cells form a dark checkerboard.
The floating egui window lets you pause, single-step, reset the deterministic
seed, change simulation speed, switch between torus and plane, and adjust torus
radii without resetting the simulation. The plane retains the same wrapping
neighbour relationships as the torus. This is a square-grid demo, not yet a port
of the Kotlin hex-grid AoC puzzle.

Click outside the controls to capture the mouse and fly. Press Escape to return
to the controls. Losing window focus also releases the mouse and clears movement.
The controls are disabled while flying.

| Input | Action while flying |
| --- | --- |
| W / S | Forward / backward in the viewing direction |
| A / D | Strafe left / right |
| Mouse | Yaw / pitch, with no roll |
| Q / E | Move down / up along the world Y axis |
| Shift | Move three times faster |
| R | Reset the camera |
| Space | Pause / resume simulation |
| N | Pause and advance one generation |
| Escape | Release the mouse |

## Structure

- `src/app.rs`: winit application lifecycle, input routing, playback, and egui controls.
- `src/camera.rs`: frame-rate-independent free-flight camera and WebGPU projection.
- `src/simulation.rs`: GPU-independent `Simulation` trait, Life example, fixed-step playback.
- `src/surface.rs`: `ParametricSurface` mapping and tiled mesh generation.
- `src/renderer.rs`: wgpu device/surface, depth-tested scene, GPU buffers, and egui overlay.
- `src/scene.wgsl`: directional lighting for the two-sided surface.

Implement `Simulation` and replace the boxed `Life` in `App::default` to add a
different cell simulation. This first interface exposes a rectangular boolean
grid; richer cell data and hex topology are future extensions. Add a
`ParametricSurface` implementation to define another mapping from normalized
`(u, v)` to world position and normal, then expose it through the surface selector.

Simulation advances independently of display refresh. Rendering uses vsync;
changing steps per second does not change camera speed. After long stalls, elapsed
time is bounded to avoid large catch-up bursts. The current mesh has one quad per
cell, with a small gap and smooth surface normals. Its GPU buffer is reused and
only updated when cells or surface parameters change. This deliberately small
renderer is a starting point; large grids will benefit from separate static
geometry and dynamic cell data, instancing, or shader-driven mapping.

The integration follows the approach of
[winit-egui-wgpu-template](https://github.com/kaphula/winit-egui-wgpu-template),
using its compatible egui 0.32 / wgpu 25 / winit 0.30 generation. wgpu is re-exported
by egui-wgpu so the UI and scene always use the same GPU API version. The engine
and simulation separation draws on the
[original Kotlin engine](https://github.com/markjfisher/advent-of-code/tree/master/visualisations/src/main/kotlin/engine)
and [Conway hex visualization](https://github.com/markjfisher/advent-of-code/blob/master/visualisations/src/main/kotlin/advents/conwayhex/ConwayHex2020Day24.kt).

## Validation

```sh
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo run -- --smoke-test
```

The smoke test opens a real window, renders 120 frames, then exits. It requires
a display and GPU (or a working software graphics adapter). Unit tests cover
wrapping Life rules, playback timing, torus seams/normals, and camera invariants.
For a manual interaction check, fly around and through the torus, release the
mouse, change surfaces and radii, pause/step/reset, resize the window, and switch
focus while holding a movement key. `RUST_LOG=info cargo run` reports the adapter.

## Next milestones

- Richer simulation data, hex grids, and selecting/loading simulations.
- Interpolated cell transitions and configurable rendering/frame pacing.
- Camera paths, capture, and recording.
- Browser entry point, asynchronous GPU startup, canvas sizing, and pointer lock.
  WebGPU/WebAssembly is a goal; this initial entry point is desktop-only.
- Surface picking and interaction with individual cells.
