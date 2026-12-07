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

Choose a simulator in the floating controls:

| Simulator | Required board geometry | Rules | Seed / colours |
| --- | --- | --- | --- |
| Conway's Life | Squares, eight neighbours | Birth at 3; survive at 2 or 3 | Repeatable random seed; mint alive, dark dead |
| AoC 2020 Day 24 | Pointy or flat hexagons, six neighbours | White becomes black at 2; black survives at 1 or 2 | Published 20-path example; black / white tiles |

Both run on an 80 × 40 wrapping board. A simulator declares its required cell
geometry through `Simulation::board()`; the renderer takes that board directly,
so a hex simulation cannot accidentally be displayed as a square grid. Surface
shape is a separate choice: both geometries can map onto the torus or plane.

Pause, single-step, reset, change speed, switch surface shape, or adjust the torus
radii from the controls. Changing surface shape preserves simulation state.
Changing simulator starts that simulator's seed at generation zero, clears pending
ticks, and preserves camera, surface shape, speed, and pause state. Hex simulators
also offer **Pointy / Flat** orientation buttons. Changing orientation restarts
the seed because it changes the rectangular board's seam connections; selecting
the current orientation leaves the running simulation unchanged.

The hex example starts with 10 black tiles. Its walks use `e`, `se`, `sw`, `w`,
`nw`, `ne`; repeated visits flip a tile back to white. Updates are simultaneous.
The rules and seed come from
[Day24.kt](https://github.com/markjfisher/advent-of-code/blob/master/advents/src/main/kotlin/net/fish/y2020/Day24.kt).
Unlike the unbounded puzzle, the interactive board wraps: once activity reaches a
seam its counts can differ from the puzzle. Tests use a sufficiently large board
to verify all published counts through day 100 (2,208 black tiles). The planar
view retains the same wrapping topology as the torus.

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
- `src/simulation.rs`: GPU-independent `Simulation` contract, cell colours, fixed-step playback.
- `src/simulations/life.rs`: square Conway's Life.
- `src/simulations/hex_floor.rs`: AoC Day 24 rules, direction parsing, and seed reset.
- `src/simulations/mod.rs`: simulator selection and construction.
- `src/board.rs`: common board interface and square layout.
- `src/board/hex.rs`: reusable `HexBoard`, axial coordinates, wrapping neighbours,
  and pointy/flat UV footprints; independent of all simulators.
- `src/surface.rs`: `ParametricSurface` mapping and tiled mesh generation.
- `src/renderer.rs`: wgpu device/surface, depth-tested scene, GPU buffers, and egui overlay.
- `src/scene.wgsl`: directional lighting for the two-sided surface.

Implement `Simulation` in a new file under `src/simulations/`, return a `Board`
with the geometry that the simulator requires, and register it in `SimulationKind`
to expose it in the selector. Cell states are row-major booleans; each simulator
supplies their meaning, colours, and rules. To support another cell geometry,
extend `CellGeometry` and its adjacency/footprints in `Board`. The surface equations
and GPU renderer do not need simulator-specific implementations.

`HexBoard` can be used directly by any simulator:

```rust
use crate::board::{Board, hex::{HexBoard, HexOrientation}};

let hex = HexBoard::new(80, 40, HexOrientation::Flat);
let (q, r) = hex.axial(0);          // storage index -> axial coordinates
let index = hex.index(q, r);       // axial coordinates -> wrapped index
let neighbours = hex.neighbours(index); // six adjacent indices
let board: Board = hex.into();    // common simulation/rendering interface
```

Cell state and rules remain in the simulator. `HexBoard` provides topology and
layout only. A hex simulator implements `Simulation::set_hex_orientation` to
rebuild its board and re-seed (returning whether anything changed); non-hex
simulators use the default no-op. Day 24 stores its axial seed walks so it can
place the same pattern correctly in either orientation.

Pointy hexes use odd-row offset storage and need an even row count for wrapping.
Flat hexes use odd-column offset storage and need an even column count. Both use
the same axial coordinates and six directions; the Day 24 direction names remain
logical directions from the original pointy layout when rendered flat. These
constraints match the Kotlin
[WrappingHexGrid](https://github.com/markjfisher/advent-of-code/blob/master/advents/src/main/kotlin/net/fish/geometry/hex/WrappingHexGrid.kt).
The 80 × 40 demo supports both orientations. Other simulators can use the board's
`supports_orientation` check; incompatible choices are disabled in the controls.
Hex corners and centers are mapped through the surface equation and triangulated
as a six-triangle fan, following the shape of the Kotlin mapper's meshes. Corners
crossing a torus seam are evaluated at their original UVs on the periodic surface;
we do not interpolate a polygon across the whole parameter domain. A plane shows
the staggered boundary rather than clipping edge hexagons. Curved surfaces and
UV aspect ratios can distort cell shapes.

Add a `ParametricSurface` implementation to define another mapping from `(u, v)`
to world position and normal, then expose it through the surface selector.

Simulation advances independently of display refresh. Rendering uses vsync;
changing steps per second does not change camera speed. After long stalls, elapsed
time is bounded to avoid large catch-up bursts. The mesh uses square or hex cell polygons
with a small gap, center-fan triangulation, and smooth surface normals. Its GPU buffer is reused and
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

The smoke test opens a real window and renders 180 frames, switching between
squares, pointy hexes, and flat hexes on both surface shapes before exiting. It requires
a display and GPU (or a working software graphics adapter). Unit tests cover
Life and Day 24 rules, hex direction parsing, the published Day 24 counts,
wrapping adjacency and shared hex edges in both orientations, simulator and
orientation switching, all mesh layouts
on both surfaces, playback timing, torus seams/normals, and camera invariants.
For a manual interaction check, fly around and through the torus, release the
mouse, change surfaces and radii, pause/step/reset, resize the window, and switch
focus while holding a movement key. `RUST_LOG=info cargo run` reports the adapter.

## Next milestones

- Richer simulation data, additional board geometries, and loading custom puzzle inputs.
- Interpolated cell transitions and configurable rendering/frame pacing.
- Camera paths, capture, and recording.
- Browser entry point, asynchronous GPU startup, canvas sizing, and pointer lock.
  WebGPU/WebAssembly is a goal; this initial entry point is desktop-only.
- Surface picking and interaction with individual cells.
