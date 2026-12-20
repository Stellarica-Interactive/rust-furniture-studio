# Furniture Studio

Design a plywood TV stand on a native desktop and take a cut list, drilling schedule and assembly manual to the workshop. The editor and command line run locally, without an account or service. Licensed under [GPL version 2](LICENSE).

![Windows viewport with an oak TV stand and its cut list](docs/studio.png)

## Start here

Install stable Rust with Cargo and a native linker. The project uses Rust 2024 and a checked-in lockfile. On Windows use the MSVC Rust toolchain and Visual Studio C++ Build Tools. On macOS install Xcode Command Line Tools. Linux requires a Wayland or X11 desktop and a working graphics driver. Native dialogs use the desktop portal on Linux.

~~~sh
cargo run --locked --release -p studio
~~~

1. Set the outside width, height, depth and number of open bays. Drag the values or click and type millimetres. Measure the actual plywood thickness.
2. Select a veneer and enter usable sheet dimensions after trimming, along grain first. Enter the saw kerf and local prices, or import [an offer](examples/offer.json). The offer must match the finish and thickness. Changing quoted stock clears the custom SKU. Confirm the price before ordering.
3. Drag to orbit, scroll to zoom, or use Front for an orthographic elevation. Select a panel to see its joints. Fade and Hide only affect the design preview.
4. Review Sheet layout. Grain runs to the right. Hover a panel to see its placement. In Assembly, play the sequence or advance one step at a time.
5. Save as a JSON project. Export workshop files creates a fresh numbered folder inside the chosen directory.

## Hinged doors and Art Deco fronts

![A walnut stand with three Sunburst doors partway through the opening animation](docs/doors.png)

Open [the walnut sample](examples/deco.json) or choose **Add all doors** under **Doors / Hinge side**. Each bay can have a left hinge, right hinge or no door. The side is as seen from the front. Select Plain, Sunburst, Chevron or Skyline to change all fitted fronts. In Design, use **Open**, **Close**, **Loop** or drag the angle slider from 0° to 90°. The slider stops playback. Save stores the design, independent of the preview angle.

Each inset panel has a 3 mm reveal on all sides. Its two face hinges share an axis halfway across the side gap, 2 mm ahead of the cabinet. Left hinge centres are 38 mm from the top and bottom, right centres 75 mm, so opposite hinges can share a divider. The illustrated pull is 16 mm square with 10 mm projection, centred vertically, 30 mm from the free edge. Hardware is schematic. Confirm load rating, clearance and pilot pattern with the selected kit before cutting. The kit price includes two hinges, one pull and their fixings. Ornament costs are excluded.

The exported **fittings.csv** gives axis and pull centres. Use the actual fitting template for screw holes. Each **door-N.svg** is a full-size front view with 3 mm brass-coloured lines over a 5.6 mm dark border and a red pull centre mark. The artwork represents a surface finish. Sheet DXFs contain blank outlines only. The glTF includes an open–close rotation track and moving decorative strips. Use a glTF viewer with animation playback.

## Headless workflow

~~~sh
cargo run --locked -p cli -- examples/deco.json walnut
cargo run --locked -p cli -- examples/tv-stand.json job
cargo run --locked -p cli -- examples/tv-stand.json examples/offer.json alternate
~~~

The last argument is a **new directory** under an existing parent. An existing job is never overwritten. With just the output directory, the CLI uses the built-in project. Inspect the exit status before using the output. A failed write can leave a partial directory.

The [example](examples/tv-stand.json) is 1400 × 460 × 400 mm with three bays. Seven panels and 36 screws use two 2440 × 1220 mm sheets. The alternate example fits on one 2500 × 1250 mm sheet. These prices are illustrative and exclude tax, labour, finishing, tooling and delivery.

| Output | How to use it |
| --- | --- |
| project.json | Reopen the job, including local stock and price data |
| cuts.csv | Grain length, cross-grain width, thickness, sheet number and top-left XY in mm |
| sheet-N.svg | Labelled sheet with the same origin as the CSV |
| sheet-N.dxf | Finished outlines on named layers in mm, origin at lower left, Y up. Apply your own tool compensation |
| drilling.csv | One row per screw. Mark cabinet left as seen from the front before turning panels over. X always starts at that mark. Measure from the front on horizontal panels and up from the base on the back |
| manual.pdf | A4 assembly sequence, tools, hole positions and schematic diagrams. Use written dimensions |
| order.txt | Stock code, quantities and integer cost in cents |
| stand.gltf | Self-contained glTF 2 scene in metres with named panels and optional animated doors |

## Design envelope

Version 1 builds one rectangular carcass with optional inset doors with full-width top and base, vertical sides and dividers, and a full overlay back in the same plywood. The stand has no feet, cable holes or edge banding. Screw heads are visible. Stock and screws are user-supplied. The example uses countersunk 4 × 45 mm wood screws.

- Width 400–3000 mm, height 250–900 mm, depth 240–800 mm, 1–6 bays with at least 120 mm clear width.
- Thickness 15–22 mm in 0.002 mm increments so the centre of each edge is representable. Sheet sides 200–6000 mm. Kerf 0–10 mm. Every blank must fit with grain locked.
- The model checks dimension feasibility, panel interference and straight insertion paths. It does not calculate load capacity, sag, tip stability, screw strength, driver clearance or installation conditions. Verify the design and fastening system for the intended load and site before construction. Test on scrap and confirm actual cutting tolerances.

## Engineering notes

All application logic is Rust. The GPU shader uses WGSL. No web runtime is bundled. Native eframe hosts egui, winit and wgpu with one compatible window and device lifecycle. WebAssembly remains future work.

| Workspace crates | Responsibilities |
| --- | --- |
| model, constraints | Serde versioned inputs, typed micrometres, panel generation. For upright i, X is floor(i × (width − thickness) / bays). Each pitch differs by at most one micrometre |
| materials, supplier | Plywood validation, linear material colour and roughness, offline JSON stock offers and integer quotes |
| joinery, assembly, instructions | Butt joints, fastener centres, panel precedence and straight insertion constraints. A stable topological sort rejects cycles. Each step owns the joints completed at that step and drives tools, quantities, playback, explosion and print |
| cutting | Enumerate distinct grain-locked blank orders for small jobs and grouped orders plus descending-size candidates for larger jobs, pack first-fit strips in parallel with Rayon, then minimize sheet count followed by total strip height. Geo checks integer rectangle containment. This heuristic has no global optimality guarantee |
| manufacturing | Standalone entry point `manufacturing::plan(&project)`. Returns a complete plan or a validation error. No windowing, GPU or file I/O dependency |
| geometry, renderer | Glam cuboids and parry3d CPU picking avoid GPU readback for at most sixteen panels and their fittings. A persistent wgpu pipeline intersects analytic boxes, with procedural grain, GGX reflection, hemispherical fill and direct shadows. Fade composites one transparent layer. Wireframe shows visible edges |
| exchange | Serde JSON, pdf-writer for vector print output, dxf for CAD entities, svg for layouts and gltf-json with one shared indexed cube |
| studio, cli | Native editor with rfd dialogs and headless exporter. Both use tracing |

Project JSON stores integer micrometres and integer cents. The 3D origin is the lower left rear, with X right, Y up and Z toward the front. Manufacturing arithmetic stays integral. Floating point is confined to display, spatial queries and graphics interchange.

## Verify

~~~sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo bench --locked -p manufacturing --bench planning
~~~

The benchmark reports elapsed time per full plan for one, three and six bays. Tests cover clearance, cycles, deterministic placement, project round trips, export readback and property-based sheet constraints. CI builds and tests on Windows, macOS and Linux. The interactive viewport still needs a graphics-capable machine for visual checks.
