# Furniture Studio

Design a living room cabinet or TV stand on a native desktop and take a cut list, drilling schedule and assembly manual to the workshop. The editor and command line run locally, without an account or service. Licensed under [GPL version 2](LICENSE).

![Ivory cabinet with one pair of full-height doors partly open](docs/tall-doors.png)

## Start here

Install stable Rust with Cargo and a native linker. The project uses Rust 2024 and a checked-in lockfile. On Windows use the MSVC Rust toolchain and Visual Studio C++ Build Tools. On macOS install Xcode Command Line Tools. Linux requires a Wayland or X11 desktop and a working graphics driver. Native dialogs use the desktop portal on Linux.

~~~sh
cargo run --locked --release -p studio
~~~

1. Choose **Living room cabinet** or **TV stand**. Set the outside width, height and depth. Drag the values or click and type millimetres. Check the measured board thickness.
2. Choose **Materials & thickness** or a local veneer. Enter usable planning sheet dimensions after trimming, along grain first. Enter the saw kerf and local prices, or import [an offer](examples/offer.json). The offer must match the finish and thickness. Changing quoted stock clears the custom SKU. Confirm the price before ordering.
3. Drag to orbit, scroll to zoom, or use Front for an orthographic elevation. Select a panel to see its joints. Fade and Hide only affect the design preview.
4. Review Sheet layout. Grain runs to the right. Hover a panel to see its placement. In Assembly, play the sequence or advance one step at a time.
5. Save as a JSON project. Export workshop files creates a fresh numbered folder inside the chosen directory.

## Portuguese cut-to-size materials

Open [the mixed cabinet](examples/portugal.json) or [the melamine TV stand](examples/melamina.json) and select **Materials & thickness**.

![Mixed cabinet with a walnut top, natural oak sides, light shelves and white fronts](docs/portugal.png)

1. Choose **Case & default** for the sides and all groups that inherit their finish and thickness. Choose a sample and an available thickness. Preview colours and grain are approximate.
2. Select **Top**, **Base**, **Dividers**, **Shelves**, **Doors** or **Back** and choose another sample or thickness. Clear **Override case material** to restore inheritance. An override applies to the whole group. When the current gauge is unavailable, selecting a new finish starts at 19 mm.
3. Review the cut list and **Planning sheet**. Each distinct board specification gets separate sheets. The planner preserves the outside dimensions, adjusts clear openings and hinge clearances, and uses the actual upright centres for screws. The sheet layout is for planning. Cut-to-size prices use the finished panel area.
4. Export the workshop packet. Use **pedido-pt.csv** as a checklist for entering quantities and finished sizes in each linked shop. Check the supplier's grain orientation, rounding and edging rules before placing an order. Nothing is sent automatically.

The offline catalogue was checked on 20 December 2026. Recheck availability and prices before purchase.

- [PeçaPronta](https://pecapronta.pt/configurar) lists 19 decors across wood, linen, stone and solid colours, with 8, 16 and 19 mm options. The app requests plain cuts without edging. It uses 50 × 50 to 2760 × 2000 mm, the cut limits observed in the configurator. The [FAQ](https://pecapronta.pt/faq) describes the larger nominal sheet. A supplier quote is required. The subtotal excludes unpriced boards.
- [A Minha Fábrica](https://aminhafabrica.pt/) covers [8 mm](https://aminhafabrica.pt/produto/placa-de-madeira-melamina-8mm-para-corte-a-medida-varias-cores/), [10 mm](https://aminhafabrica.pt/produto/placa-de-madeira-melamina-10mm/), [19 mm](https://aminhafabrica.pt/produto/placa-de-madeira-melamina-19mm/) and [30 mm](https://aminhafabrica.pt/produto/placa-de-madeira-melamina-30mm/) melamine. Only available variants observed at capture are included. Prices include IVA. Four-sided edging is selectable on supported variants. The [carrier width limit](https://aminhafabrica.pt/corte-de-madeira/) is 1300 mm. The cabinet planner divides wide backs into strips. Confirm individual cut limits in the shop.
- Area is summed in square micrometres and rounded to the nearest cent once per specification. Supplier rounding, delivery, drilling and installation may change the final total. Hardware prices remain user inputs. Local stock uses the sheet price only at the quoted thickness. The original single-stock JSON offer format applies to uniform local projects.
- Project JSON stores optional `boards` overrides with a decor identifier, thickness in micrometres and an edging flag. Original plywood projects retain their local settings. The 3D view and glTF use each panel's colour. Edging is an order option measured at the finished size and has no separate mesh or machining allowance.

[Preview the melamine TV stand](docs/melamina.png)

## Cabinet layout

The desktop starts with [an ivory cabinet](examples/living-room.json) measuring 2100 × 2200 × 420 mm, with 12 display openings and three lower cupboards. These are example dimensions. Switch between the two design types to keep one draft of each while editing. Save drafts before opening a file or exiting.

![Numbered front elevation and compartment controls](docs/compartments.png)

- **Select** an opening in the front elevation on the left. **Enlarge** shows a dimensioned view. The highlighted cell is the edit target. Tan cells have doors.
- **Split** a selected opening into two empty ones with **Add divider** or **Add shelf**. The percentage is measured from the left or bottom. This replaces any doors and interior shelves in the selection. **Undo** restores the previous layout.
- **Resize shared boundaries** by millimetres measured from the case left or bottom to a board's left or lower edge. All aligned edges move together. **Inside shelves** adds up to eight recessed boards without dividing the door. Edit their heights individually or use **Space evenly**.
- **Merge** by selecting one corner and Shift-clicking the opposite corner, or use **Merge…** then click the other corner. **Merge selection** removes the interior boards and fronts. The highlighted rectangle must contain whole openings.
- **Cover a stack** by selecting openings 1 and 13 as the two corners in the starting layout. Choose **Pair** under the keep-shelves option. The [tall doors example](examples/tall-doors.json) shows the result. It keeps five shelf heights and recesses the boards 5 mm behind the doors. **Left** and **Right** select a single door by hinge side. Use **Open** in the compartment controls to remove the front.
- The **Doors** playback controls above the viewport move all leaves. Existing Art Deco artwork also works on the new fronts.

Cabinet projects store opening edges as integer millionths of panel pitch. Changing overall dimensions scales the layout. Board dimensions and shop coordinates are calculated in whole micrometres. At a T joint the continuous panel runs through. At a cross the vertical panel runs through. Internal panels use two angle brackets at each end. The bracket price includes fixings. The overlay back is divided horizontally to fit the stock width.

## Hinged doors and Art Deco fronts

![A walnut stand with three Sunburst doors partway through the opening animation](docs/doors.png)

For a TV stand, open [the walnut sample](examples/deco.json) or choose **Add all doors** under **Doors / Hinge side**. Each bay can have a left hinge, right hinge or no door. The side is as seen from the front. Select Plain, Sunburst, Chevron or Skyline to change all fitted fronts. In Design, use **Open**, **Close**, **Loop** or drag the angle slider up to 90°. Where opposing hinges share a divider, the studio may reduce simultaneous travel to keep projecting handles clear of each other. The same limit applies in glTF. The slider stops playback. Save stores the design, independent of the preview angle.

Each inset panel has a 3 mm reveal on all sides. Its face hinges share an axis halfway across the side gap, 2 mm ahead of the cabinet. Initial end offsets are 38 mm on the left and 75 mm on the right. Shared supports can shift the centres to avoid overlapping plates. The estimate uses two hinges per leaf up to 900 mm high, three up to 1550 mm, four up to 2200 mm and five above that. These are planning assumptions. Hardware is schematic. Confirm load rating, clearance and pilot pattern with the selected kit before cutting. The kit price includes all hinges for one leaf, one pull and their fixings. Ornament costs are excluded.

## Handles and screw heads

Open the [mixed hardware example](examples/handles.json) and select **Inspect handles**. Click a compartment with a door, drag to orbit and scroll to zoom. Try **Loop** to follow the hardware through a swing. **Done** returns to the previous view.

| [Stepped brass pulls](docs/stepped.png) | [Nickel knob](docs/handles.png) | [Hinge with cross-drive screws](docs/hinge.png) |
| --- | --- | --- |
| ![Two stepped pulls](docs/stepped.png) | ![Custom handle on opening 2](docs/handles.png) | ![Close-up of the hinge leaf and segmented pin](docs/hinge.png) |

Set the project default under **Door handles**. On a cabinet, tick **Custom handle for this opening** to change one opening or pair of doors. Clear it to follow the project default again.

- Choose a square knob, round knob, T-bar, bridge or stepped Deco pull in brass, nickel or black. Existing files default to the original 16 mm square brass knob with 10 mm projection.
- Bars can be vertical or horizontal. Knobs and vertical bars sit 30 mm from the free edge at mid-height. Horizontal bars sit in the centre of the door. Bridge and stepped pulls use two bolts with selectable spacing. The planner rejects a handle that exceeds the clear face.
- **Inspect screws** steps through the visible panels and fittings. Hover over the case screw description for drilling coordinates. Head positions on the top, underside and back come from the drilling schedule. Each hinge leaf shows two illustrative screws. The inside of the door shows one head per handle bolt. Bracket kits are scheduled separately and their fixings are omitted from the preview.

**fittings.csv** and the manual list the hinge stations and handle bolt coordinates in millimetres from the lower left of each door as viewed from the front. Each full-size **door-N.svg** marks each bolt centre in red and shows any surface artwork. Use the actual hardware template for pilot diameters, depths and hinge holes. **order.txt** lists handle specifications by door. Pricing stays within the door kit for all styles. Sheet DXFs contain blank outlines only. The animated glTF includes the pulls, fasteners, hinges and decorative strips.

## Headless workflow

~~~sh
cargo run --locked -p cli -- examples/portugal.json portugal-job
cargo run --locked -p cli -- examples/melamina.json melamina-job
cargo run --locked -p cli -- --cabinet living-room
cargo run --locked -p cli -- examples/tall-doors.json tall
cargo run --locked -p cli -- examples/handles.json handles
cargo run --locked -p cli -- examples/deco.json walnut
cargo run --locked -p cli -- examples/tv-stand.json job
cargo run --locked -p cli -- examples/tv-stand.json examples/offer.json alternate
~~~

The last argument is a **new directory** under an existing parent. An existing job is never overwritten. With just the output directory, the CLI uses the built-in TV stand. Inspect the exit status before using the output. A failed write can leave a partial directory.

The [example](examples/tv-stand.json) is 1400 × 460 × 400 mm with three bays. Seven panels and 36 screws use two 2440 × 1220 mm sheets. The alternate example fits on one 2500 × 1250 mm sheet. These prices are illustrative and exclude tax, labour, finishing, tooling and delivery.

| Output | How to use it |
| --- | --- |
| project.json | Reopen the job, including local stock and price data |
| cuts.csv | Grain length, cross-grain width, thickness, sheet number, top-left XY in mm and stock ID |
| pedido-pt.csv | Portuguese order checklist grouped by supplier, specification and finished dimensions. UTF-8, semicolon delimiter and decimal comma |
| sheet-N.svg | Labelled sheet with the same origin as the CSV |
| sheet-N.dxf | Finished outlines on named layers in mm, origin at lower left, Y up. Apply your own tool compensation |
| placements.csv | Cabinet panel positions and sizes in mm measured from the lower left rear |
| brackets.csv | Assembly step, panel end, support and bracket offset from that panel’s front |
| drilling.csv | One row per screw. Mark cabinet left as seen from the front before turning panels over. X always starts at that mark. Measure from the front on horizontal panels and up from the bottom of each back panel |
| manual.pdf | A4 assembly sequence, tools, hole positions and schematic diagrams. Use written dimensions |
| order.txt | Stock code, quantities and integer cost in cents |
| stand.gltf | Self-contained glTF 2 scene in metres with named panels and optional animated doors |

## Design envelope

Version 1 builds one rectangular carcass with optional inset doors with full-width top and base, vertical sides and dividers, and a full overlay back. The stand has no feet or cable holes. Screw heads are visible. Stock and screws are user-supplied. The example uses countersunk 4 × 45 mm wood screws.

- Cabinet limits are 400–3600 mm wide, 250–3200 mm high and 240–900 mm deep. Use up to 48 rectangular openings, 128 panels and 256 preview solids including fittings. Allow at least 120 mm clear width and 100 mm clearance per shelf. Doors need 206 mm opening height and 114 mm per leaf plus gaps and swing clearance. Cabinet door grain runs vertically. Both dimensions must fit the stock. Pull-out drawers, trim and anchoring hardware are outside this model.
- TV stand width 400–3000 mm, height 250–900 mm, depth 240–800 mm, 1–6 bays with at least 120 mm clear width.
- Local plywood thickness 8–30 mm in 0.002 mm increments so the centre of each edge is representable. Sheet sides 200–6000 mm. Kerf 0–10 mm. Every blank must fit with grain locked. Thin boards are intended primarily for backs. The illustrative 4 × 45 mm fasteners and hinge kits do not automatically change for different stock. Verify fixings, load capacity and panel suitability before building.
- The model checks dimension feasibility, panel interference and straight insertion paths. It does not calculate load capacity, sag, tip stability, screw strength, driver clearance or installation conditions. Verify the design and fastening system for the intended load and site before construction. Test on scrap and confirm actual cutting tolerances.

## Engineering notes

All application logic is Rust. The GPU shader uses WGSL. No web runtime is bundled. Native eframe hosts egui, winit and wgpu with one compatible window and device lifecycle. WebAssembly remains future work.

| Workspace crates | Responsibilities |
| --- | --- |
| model, constraints | Serde versioned inputs, typed micrometres, panel generation. Interior pitches account for both exterior boards and the divider or shelf thickness. Equal TV bays differ by at most one micrometre |
| materials, supplier | Local plywood and Portuguese cut-to-size variants, linear colour and roughness, offline JSON stock offers and integer quotes |
| joinery, assembly, instructions | Butt joints, fastener centres, panel precedence and straight insertion constraints. A stable topological sort rejects cycles. Each step owns the joints completed at that step and drives tools, quantities, playback, explosion and print |
| cutting | Enumerate distinct grain-locked blank orders for small jobs and grouped orders plus descending-size candidates for larger jobs, pack first-fit strips in parallel with Rayon, then minimize sheet count followed by total strip height. Geo checks integer rectangle containment. This heuristic has no global optimality guarantee |
| manufacturing | Standalone entry point `manufacturing::plan(&project)`. Returns a complete plan or a validation error. No windowing, GPU or file I/O dependency |
| geometry, renderer | Glam cuboids and parry3d CPU picking avoid GPU readback for up to 256 solids including fittings. A persistent wgpu pipeline intersects analytic boxes and cylinders, shades face-local screw heads from a reusable storage buffer, with procedural grain, GGX reflection, hemispherical fill and direct shadows. Fade composites one transparent layer. Wireframe shows visible edges |
| exchange | Serde JSON, pdf-writer for vector print output, dxf for CAD entities, svg for layouts and gltf-json with shared panel, hardware and screw meshes |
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