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
| Conway's Life | Squares, eight neighbours | Birth at 3; survive at 2 or 3 | Repeatable random seed; mint alive, normal-coloured off |
| AoC 2020 Day 24 | Pointy or flat hexagons, six neighbours | White becomes black at 2; black survives at 1 or 2 | Published 20-path example; white active tiles, normal-coloured off |

The two grid simulators run on a wrapping board with cell counts supplied by the selected surface. A simulator declares its required cell
geometry through `Simulation::board()`; the renderer takes that board directly,
so a hex simulation cannot accidentally be displayed as a square grid. Surface
shape is a separate choice: both geometries can map onto any of the surfaces below.

Pause, single-step, reset, change speed, switch surface shape, or adjust surface
parameters from the controls. Changing surface parameters preserves simulation state unless the cell counts change;
changing cell counts restarts the seed.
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
The controls are disabled while flying. Drag the controls window's lower-right
corner to resize it. Press **backtick / tilde (` / ~)** to show or hide the window;
showing it releases mouse capture so you can use it. Its size and position are
retained while hidden. The shortcut also works while a UI field has focus.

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

## Parametric surfaces

The **Surface** selector offers Plane, Torus, Trefoil, Torus knot, Decorated knot,
Epitrochoid, and Three-factor. Open **Surface parameters** to edit the selected
shape. **Fit camera to scene** frames the whole shape without changing its
simulation. Switching shapes resets their parameters to defaults and preserves
appearance settings. Cell states are preserved when the cell counts stay the same.

- Plane: width and height; Torus: major radius and tube radius.
- Trefoil: path scale and tube radius.
- Torus knot: integer winding counts `p`, `q`, path major/minor radii, scale,
  and tube radius. Preset buttons provide 3/7 and 11/17 knots. Winding counts
  must be coprime to describe a single closed knot.
- Decorated knot: 4b, 7a, 7b, 10b, or 11c, plus scale and tube radius.
- Epitrochoid: integer radii `a`, `b`, pen offset `c`, scale, and tube radius.
  The path period accounts for the ratio `a/b` so the seam closes.
- Three-factor: three integer frequencies, scale, and tube radius.

**Cells X / Y** sliders set independent board dimensions live in the surface parameters.
X runs along the path and Y around its tube (the two parameter axes on a plane).
Defaults are 80 × 40 for Plane/Torus, 192 × 16 for Trefoil, 384 × 12 for
Torus knot, and 320 × 12 for the other path surfaces. These longer, narrower
boards give tubular shapes more cells along their length.

Counts must be even so both hex orientations remain available: X 4–4096,
Y 4–1024, with at most 65,536 cells total (8× the previous limit). Sliders step by 2 and limit their ranges
based on the other axis to stay within that total. Resizing restarts the current simulator's
seed at generation zero, clears pending ticks and fades, and retains its palette,
opacity, gap, animation controls, hex orientation, and paused state. Switching
simulators also uses the selected surface's dimensions. Small wrapping boards
can change the AoC seed/results through boundary wrapping.

Invalid parameter combinations show an explanation and keep the last valid
surface visible. Larger tube radii can overlap at tight bends; this is allowed.
Defaults use relatively thin tubes to make the paths easier to see.
**Mesh detail** (1–6) subdivides each cell's triangles before evaluating the
surface, improving curvature without changing cell count or simulation rules.
Higher detail costs more memory and rendering time. Increasing the cell count
reduces mesh detail automatically if needed to keep the vertex buffer below
256 MiB; the detail slider shows the allowed range (up to 2 at 65,536 cells).
A denser grid already samples the surface more finely. Large boards, especially
with animated transparency, may still reduce frame rate; this is a capacity
limit, not a smooth-frame-rate guarantee.

The centerline equations are adapted from the original
[Knots.kt](https://github.com/markjfisher/advent-of-code/blob/master/advents/src/main/kotlin/net/fish/geometry/knots/Knots.kt)
and [TrefoilPathCreator](https://github.com/markjfisher/advent-of-code/blob/62103b840bc10035cf7e727e8b5cdb64a2a1ee82/advents/src/main/kotlin/net/fish/geometry/paths/TrefoilPathCreator.kt).
A path is sampled approximately uniformly by arc length. Parallel-transport
frames provide a smooth orientation along it, with residual twist distributed
around the loop so the frame closes at the seam. A circular cross-section then
creates the surface: `S(u,v) = C(u) + r * (N(u) cos(2πv) + B(u) sin(2πv))`.
Both board axes wrap around this tube independently of the chosen cell geometry.

The **steps / second** slider gives extra space to slow playback: 0–2 in 0.1
increments, then 3–30 in whole steps. You can also click its value and type a
speed. At 0.1, a generation lasts 10 seconds, allowing long fades; at 0, no new
generations run and existing fades finish using the last nonzero speed.
Single-step still works at zero. Changing speed clears accumulated tick time.

**Camera settings → vertical FOV** adjusts the field of view live from **10° to
175°** (default **55°**), including during camera-path playback. Very wide angles
produce strong perspective stretching toward the edges; this is a perspective
projection, not a fisheye lens. **Fit camera to scene** uses the selected FOV.
Reset camera restores 55°.

## Lorenz attractor: a free-space simulation

Choose **Lorenz attractor** in the simulator selector. Two cyan/orange trajectories
start at `(1,1,1)` and `(1+ε,1,1)` and evolve through the same three-dimensional
vector field. Their growing separation demonstrates sensitivity to initial
conditions. This uses world-space tube meshes and moving tip markers, with no
board, cell states, or surface mapping.

Controls include σ, ρ, β, initial separation, trail sample count, and trail
radius. **Classic chaos** restores σ=10, ρ=28, β=8/3; **Converge to origin** sets
ρ=0.5. Changing equation parameters or the initial separation re-seeds both
trajectories. Reset precomputes 20 model seconds so there is immediately a shape
to explore. Trails retain a bounded history, with older samples drawn darker.
These are the standard [Lorenz equations](https://itp.uni-frankfurt.de/~nevermann/lorenz/).

The solver uses double-precision RK4 with a fixed 0.005 model-second step.
**Simulation speed** 6 means one model second per real second; 0 stops evolution.
Pause/Step/Reset work here too; a single Step advances 0.05 model seconds.
The numerical timestep stays fixed when display or playback speed changes.
Chaotic trajectories are numerically sensitive over long times, so the solver
is intended for exploration rather than exact long-term prediction.

The camera frames the attractor on selection. **Fit camera to scene**, free
flight, FOV, and captured camera routes work normally. There is no surface
centreline route for this scene, and board/surface/cell-appearance controls are
hidden. Returning to a grid simulator restores its surface mapping.

## Camera paths

Open **Camera paths** to select a route:

- **Surface centreline** flies inside the torus or current parametric tube.
  Camera-up uses the very same transported normal used to sweep the surface,
  allowing natural banking/roll without a world-up flip. **Look ahead % of path**
  aims toward a point further along the curve; 0 follows the tangent directly.
  **Reverse direction** and **Roll offset** adjust the direction and seating angle.
  Plane has no centreline; its route controls are disabled.
- **Captured keyframes** defines a route from your own views. Fly to a position,
  release the mouse, and click **Add current camera pose**. Repeat at least twice.
  Each pose stores position and orientation (including roll). Edit X/Y/Z, replace
  a pose with **Use current view**, or remove it. Travel follows straight segments
  with eased motion at each stop and quaternion orientation interpolation.
  Each segment takes an equal share of the total duration; looping includes the
  segment from the last pose back to the first.

Both offer **seconds / route**, **Loop route**, **route position** scrubbing,
**Play camera / Pause camera**, and **Start of route**. Camera playback uses
elapsed frame time independently of simulation speed or pause. Centreline travel
is approximately uniform by arc length and independent of board resolution.
Surface parameter changes update the centreline immediately; switching to Plane
stops centreline playback. Look-ahead can cut the view across tight bends, and
captured segments can cross walls: there is no collision avoidance.

Clicking the scene takes manual control at the current position and heading,
returning roll to the free-flight world-up convention. Reset and Fit camera also
stop route playback. Camera-path settings and captured poses last for this
application session; file save/load is not implemented yet.

The look-ahead/normal-up approach follows the Kotlin
[CameraPath](https://github.com/markjfisher/advent-of-code/blob/62103b840bc10035cf7e727e8b5cdb64a2a1ee82/advents/src/main/kotlin/net/fish/geometry/paths/CameraPath.kt).

## Cell appearance

Each simulator owns its **Cell appearance** controls. The board only supplies
cell positions, neighbours, and polygon footprints.

- **Gap % (0–50):** shrinks the cell footprint towards its center by this
  percentage of its original linear size. At 0%, adjacent polygons share edges;
  at 50%, their radius/width is halved. The default is 8%. This is proportional
  in parameter space, so curved surfaces can still distort apparent distances.
- **Off opacity % (0–100):** controls settled off cells only. At 0 they are
  invisible; at 100 the normal-coloured surface is opaque. On cells remain fully
  opaque. Transitions interpolate alpha along with RGB using the selected curve.
- **Solid colour / Ring texture:** choose an editable active colour or the
  built-in ring-and-dot texture. The texture fades in/out with activation and is
  mapped into each cell's local UV coordinates, including both hex orientations.
  Arbitrary image-file loading is not implemented yet.
- **Off saturation (0–4×):** 1× preserves the current normal palette; 0× removes
  colour, and 2–4× pushes it toward saturated colours. Brightest-channel intensity
  is preserved and boosted channels clamp to 0–1. This affects the off colour
  before transition blending, leaving the chosen on colour and alpha unchanged.
  It boosts vibrancy without reproducing Kotlin's different orientation-based bands.
- **On / active colour:** the pickable target colour (white for AoC Day 24,
  mint for Life). Off colours come from outward surface normals, using
  `RGB = (normal + 1) / 2`; there is no alternating off palette. Each vertex
  blends from this surface colour to the on colour, so the gradient follows
  curved cells and stays fixed to the surface as the camera moves.
- **Animate state changes:** smooth fades into and out of the active state.
  Disabling this snaps immediately to the simulation's current state.
- **Fade in / out % of step:** independent durations relative to the current
  generation interval. 0 means instant; 100 means one complete interval.
- **Transition curve:** choose Linear, Smoothstep (default), Ease in, Ease out,
  Kotlin original, or Custom. This controls progress from 0 to 1 during a state
  change; it does not continuously pulse settled cells. The preview shows the
  on transition in green and the inverse off transition in orange.
- **Custom → Edit curve points:** set progress values at 10%, 20%, …, 90% of
  transition time. The endpoints are fixed at 0 and 1, and values interpolate
  linearly between points. Non-monotonic shapes are allowed within 0–1.

The Kotlin original preset reproduces the sample values from
[`SurfaceOptions.calculatePercentage`](https://github.com/markjfisher/advent-of-code/blob/master/visualisations/src/main/kotlin/advents/ui/SurfaceOptions.kt),
with continuous interpolation between samples. Fade-in/out percentages control
**duration**; the transition curve controls **shape** within that duration.
To spread the Kotlin curve across a complete generation interval, set both fade
durations to 100%. For a fresh on transition the active level is `curve(t)`;
for an off transition it is `1 - curve(t)`. Mid-transition reversals interpolate
from the currently displayed level to the new target using that same curve.

For the tunnel-style appearance, choose a white on colour and set **Off opacity**
to 0%. Completed cells are opaque white; creating/destroying cells fade in/out in white
when off opacity is zero. At nonzero off opacity they blend with the visible
local surface colour. Lighting still shades both states.

Transitions interpolate **premultiplied** colour and alpha using the animated
active level `t`: `alpha = off_alpha * (1-t) + t` and
`premultiplied_RGB = off_RGB * off_alpha * (1-t) + on_RGB * t`.
The result is converted back to straight alpha for rendering. This prevents
hidden RGB in a fully transparent off cell from causing bright colour flashes.
The same calculation runs in reverse for off transitions; curve timing and
mid-transition reversals still apply.
The original
[`GameWorld.itemToColour`](https://github.com/markjfisher/advent-of-code/blob/62103b840bc10035cf7e727e8b5cdb64a2a1ee82/visualisations/src/main/kotlin/engine/GameWorld.kt#L338)
used the tile orientation matrix's diagonal scaled by 0.65 and offset by 0.1;
this version uses the surface normal directly, so its gradient is not an exact
reproduction of that orientation-based palette.

Transitions can reverse midway without jumping. Simulation pause stops new
steps, while current transitions finish and then stop. Single-step
therefore still animates. Reset and orientation changes snap to the seed.
Appearance settings are retained per simulator when switching away and back
within the running application; they are not saved across application launches.
These presentation choices never change the simulation rules or neighbour graph.

Transparency uses opaque depth-writing draws followed by back-to-front sorted
translucent triangles without depth writes. Invisible triangles are omitted.
Sorting updates when the camera moves, as well as when the mesh changes. This
is conventional triangle-centroid sorting, not order-independent transparency;
intersecting geometry or cyclic overlaps may need a more advanced method later.

## Structure

- `src/app.rs`: winit application lifecycle, input routing, playback, and egui controls.
- `src/camera.rs`: free-flight camera, quaternion path poses, and WebGPU projection.
- `src/camera_path.rs`: centreline/keyframe routes, playback, and route controls.
- `src/simulation.rs`: `Simulation` contract with optional boards, free-space geometry, and fixed/continuous playback.
- `src/appearance.rs`: `CellAppearance` interface and optional binary fades, textures,
  palette, gap, opacity, and simulator-owned controls.
- `src/transition.rs`: transition presets, percentage-map interpolation, custom
  curve controls and on/off preview.
- `src/transparency.rs`: opaque/translucent partitioning and camera-dependent sorting.
- `src/simulations/lorenz.rs`: continuous Lorenz system, RK4 integration, and 3D trail geometry.
- `src/simulations/life.rs`: square Conway's Life.
- `src/simulations/hex_floor.rs`: AoC Day 24 rules, direction parsing, and seed reset.
- `src/simulations/mod.rs`: simulator selection and construction.
- `src/board.rs`: common board interface and square layout.
- `src/board/hex.rs`: reusable `HexBoard`, axial coordinates, wrapping neighbours,
  and pointy/flat UV footprints; independent of all simulators.
- `src/path.rs`: parametric centerlines, arc-length sampling, and closed transport frames.
- `src/surface/shapes.rs`: surface presets, validated parameters, and selection controls.
- `src/surface.rs`: `ParametricSurface` mapping, tessellation, and geometry cache.
- `src/renderer.rs`: wgpu device/surface, depth-tested scene, GPU buffers, and egui overlay.
- `src/scene.wgsl`: two-sided lighting, RGBA output, and per-cell texture blending.

Implement `Simulation` in a new file under `src/simulations/`, return `Some(&Board)`
with the geometry that a grid simulator requires, and register it in `SimulationKind`
to expose it in the selector. Grid cell states are row-major booleans; each simulator
supplies their meaning and rules. It also owns a `CellAppearance` object, exposed
through optional `appearance()` / `appearance_mut()` references. The renderer consumes per-cell base RGBA, a normal-colour contribution,
and texture strength, never the boolean state. Custom appearances can set
`normal_colour_weight` to zero to supply colours without a surface gradient.
The built-in simulators reuse `BinaryAppearance`, calling `transition_to` after
each step and `reset` on re-seeding. A simulator can instead implement the
appearance trait with its own value-to-visual mapping and egui controls. To support another cell geometry,
extend `CellGeometry` and its adjacency/footprints in `Board`. The surface equations
and GPU renderer do not need simulator-specific implementations.

For free-space simulations, leave `board()` and `appearance()` as `None`, supply
`scene_mesh()` (world-space triangle vertices), `scene_radius()` and
`scene_controls()`. Continuous models can implement `advance_continuous()` to
own their numerical clock; otherwise the shared generation clock calls `step()`.
This lets additional particle systems or mathematical curves use the existing
renderer and camera without a dummy board or binary cell appearance.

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
All surface defaults and editable cell counts support both orientations. Other simulators can use the board's
`supports_orientation` check; incompatible choices are disabled in the controls.
Hex corners and centers are mapped through the surface equation and triangulated
as a six-triangle fan, following the shape of the Kotlin mapper's meshes. Corners
crossing a periodic seam are evaluated at their original UVs on the periodic surface;
we do not interpolate a polygon across the whole parameter domain. A plane shows
the staggered boundary rather than clipping edge hexagons. Curved surfaces and
UV aspect ratios can distort cell shapes.

Add a `ParametricSurface` implementation to define another mapping from `(u, v)`
to world position and normal, then expose it through the surface selector.
For a new swept path, implement `ParametricPath::point(t)` and its `period()`;
`ClosedPath` supplies the reusable sampling and frame calculation. Register its
settings/equation in `PathKind` / `PathSettings` and a preset in `SurfaceKind`
to expose it in the existing controls. Boards and simulators need no changes.

Simulation advances independently of display refresh. Rendering uses vsync;
changing steps per second does not change camera speed. After long stalls, elapsed
time is bounded to avoid large catch-up bursts. The mesh uses square or hex cell polygons
with configurable gaps, center-fan triangulation, and smooth surface normals.
CPU geometry is cached until the surface, board layout, or gap changes; animation
updates material attributes in place. Its GPU buffer is reused and updated when geometry, appearance, or an animation
changes; translucent draws are also reordered as the camera moves. This deliberately small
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

The smoke test opens a real window and renders 720 frames, switching between
squares, pointy hexes, and flat hexes on all seven surface families before exiting. It also
forces opaque, fully invisible, translucent, and textured draws to exercise the
GPU paths, flies the centreline on tubular surfaces, and checks 65,536 flat hexes at mesh detail 2, then switches to the free-space Lorenz scene and exercises pause/step/reset. It requires
a display and GPU (or a working software graphics adapter). Unit tests cover
Life and Day 24 rules, hex direction parsing, the published Day 24 counts,
wrapping adjacency and shared hex edges in both orientations, simulator and
orientation switching, all mesh layouts
on all surface families, closed path frames and decorated variants, invalid parameters, gap extremes, fade reversal/timing, custom transition waveforms and opacity values,
transparency sorting, playback timing, torus seams/normals, and camera invariants.
For a manual interaction check, fly around and through the torus, release the
mouse, change surfaces and radii, pause/step/reset, resize the window, and switch
focus while holding a movement key. `RUST_LOG=info cargo run` reports the adapter.

## Next milestones

- Richer simulation data, additional board geometries, and loading custom puzzle inputs.
- Custom texture loading, richer materials, and configurable rendering/frame pacing.
- Camera-path save/load, spline routes, capture, and recording.
- Browser entry point, asynchronous GPU startup, canvas sizing, and pointer lock.
  WebGPU/WebAssembly is a goal; this initial entry point is desktop-only.
- Surface picking and interaction with individual cells.
