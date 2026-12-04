# Tracewright tasks

Everything still to build, in milestones. Sizes are relative:

- **S**: small, self-contained
- **M**: a solid piece of work touching a few modules
- **L**: a large feature with its own tests and fixtures
- **XL**: a major subsystem

Each task says when it counts as done. Task IDs appear in the code where
a stub returns "not implemented". `tests` in the CLI crate checks that
every ID the code mentions is listed here.

## Already done

- Board model, exact integer geometry and the copper flattening (SPEC §1, §2).
- The full design-rule checker for version 1 shapes, with 20 hand-worked fixtures (SPEC §4).
- The scorer: connections, shorts, matched groups and rules, with 6 hand-worked fixtures (SPEC §5).
- The seeded generator that routes first and strips afterwards, five profiles, and the 1,000-board suite (SPEC §6). The reference self-check passes 1,000/1,000.
- The TWB tokenizer (SPEC §3.1).
- `tw` commands: gen, drc, route, suite, roundtrip, bench and serve.
- The budgets file and runner (SPEC §8), and the viewer frame-time script.
- The board viewer: layers, pads, vias, tracks, keep-outs, ratsnest and violation markers.

## Summary

155 tasks: 20 S, 89 M, 38 L, 8 XL.

## M1. Board model and geometry

The model is enough for format version 1. Real boards need more shapes, and the router needs fast geometry on top of the exact predicates.

### TW-101 · M · Rectangular and rounded-rectangle pads

Add pad shapes beyond circles, with rotation in 90-degree steps, and extend the copper flattening so every rule sees the true outline.

**Done when:** Fixtures in `crates/tw-core/tests` cover rect-to-track, rect-to-rect and rotated cases, worked out by hand like the existing ones.

### TW-102 · L · Arbitrary-angle pad rotation

Pads rotated by any angle in thousandths of a degree, with exact predicates on the rotated outline (rational rotation or exact polygon form, no floating point in comparisons).

**Done when:** Clearance against a rotated rectangle is exact at the boundary in at least 8 hand-worked fixtures.

**Needs:** TW-101

### TW-103 · L · Arc tracks

Tracks that follow circular arcs, with exact or provably safe distance tests against segments, circles and other arcs.

**Done when:** DRC and connectivity accept arcs; fixtures include an arc passing a pad at exactly the clearance.

**Needs:** TW-101

### TW-104 · M · Polygon board outlines

Outlines made of segments and arcs instead of one rectangle, including cut-outs and slots.

**Done when:** Edge clearance is exact against polygon outlines; the generator can emit a notched outline profile.

### TW-105 · L · Copper pours and thermal reliefs

Filled copper areas per net with clearance cut-outs and thermal spokes to pads.

**Done when:** Pours are generated from a net and a boundary, checked by the DRC, and counted in connectivity.

**Needs:** TW-104

### TW-106 · M · Differential pair objects

Model two nets as a pair with target gap and coupled length; extend the scorer with pair gap and skew checks.

**Done when:** SPEC gets a §5.5 for pairs; scorer fixtures cover gap violations and skew within tolerance.

### TW-107 · M · Per-layer and per-area rules

Rules that change by layer (outer layers wider) and inside rule areas (a tighter area under a fine-pitch part).

**Done when:** The checker applies the most specific rule; fixtures show the same pair passing outside and failing inside an area.

### TW-108 · S · Net-class-to-net-class clearance table

Allow an explicit clearance for a pair of classes, overriding the larger-of-two default.

**Done when:** Fixtures cover a pair with a table entry and one without.

### TW-109 · M · Fast approximate geometry layer

A float or fixed-point geometry layer for the router's inner loop, always confirmed by the exact predicates before anything is committed.

**Done when:** Property test: on 1,000,000 random pairs the fast test never says clear when the exact test says violation.

### TW-110 · M · Board statistics

Density per layer, pin density per area, estimated wiring demand versus capacity, used by net ordering and by the viewer.

**Done when:** `tw gen` prints the statistics and they match a slow reference calculation on the pinned boards.

### TW-111 · S · Board validation errors with positions

A validator that explains structural problems (duplicate pads, zero-length tracks, nets with no pads) separately from rule violations.

**Done when:** Each problem kind has a test and a readable message.

### TW-112 · M · Spatial index with deletion

Replace the bucket grid with an index that supports insert and delete in O(log n), for incremental checking and the router.

**Done when:** DRC on the full board through the new index gives byte-identical reports to the bucket grid.

**Needs:** TW-109

## M2. TWB format

The tokenizer is done. Everything after it is not.

### TW-201 · L · TWB reader

Parse the grammar in SPEC §3.2 into a `Board`, with line and column on every error, and strict checking of integers and counts.

**Done when:** `tw roundtrip` stops failing at the reader; 40 malformed-input fixtures each report the expected position and message.

### TW-202 · M · Canonical TWB writer

Write the canonical form in SPEC §3.3.

**Done when:** `write(read(write(b))) == write(b)` byte for byte on all 1,000 suite boards.

**Needs:** TW-201

### TW-203 · M · Round-trip fuzzing

Random boards and random mutations (field changes, extreme coordinates, long names, odd Unicode) pushed through write and read.

**Done when:** 10,000 fuzz cases per run pass; failures shrink to a minimal board.

**Needs:** TW-202

### TW-204 · M · Streaming reader for large files

Read a 20-layer board with 500,000 tracks without holding the whole text in memory twice.

**Done when:** Peak memory while reading the largest generated file stays under 2x the size of the resulting board.

**Needs:** TW-201

### TW-205 · S · Format version negotiation

Reject unknown versions with a clear error; read version 1 forever.

**Done when:** Tests cover version 1, version 2 rejected and garbage versions.

**Needs:** TW-201

### TW-206 · M · Shape extensions in TWB

Add rectangular pads, arcs, pours and polygon outlines to the format (version 2) with canonical forms.

**Done when:** Round trip covers every new shape; version 1 files still read unchanged.

**Needs:** TW-101, TW-103, TW-104, TW-105

### TW-207 · M · Interchange import: generic netlist

Import a plain netlist (parts, pins, nets) plus a placement file into a problem board.

**Done when:** Documented netlist format; a converter test builds the tiny board from its netlist.

**Needs:** TW-201

### TW-208 · L · Interchange import and export: common board exchange formats

Read and write at least one widely used open board exchange format, mapping layers, rules and shapes with a written list of what cannot be mapped.

**Done when:** Round trip through the exchange format keeps every version 1 object.

**Needs:** TW-206

### TW-209 · S · Pretty diff of two boards

`tw diff a.twb b.twb` lists added, removed and moved objects.

**Done when:** Diff of a board against itself is empty; a moved via is reported once.

**Needs:** TW-201

### TW-210 · M · Session files

Save router state (fixed nets, locked tracks, routing passes) next to the board so a run can resume.

**Done when:** Resume after a kill gives the same result as an uninterrupted run with the same seed.

**Needs:** TW-202, TW-907

## M3. Design-rule checker

The full checker is done for version 1 shapes and passes 20 hand-worked fixtures. It is single-threaded and has no incremental mode.

### TW-301 · M · Rule fixtures for new shapes

Hand-worked fixtures for every shape added in M1, including boundary-exact cases.

**Done when:** At least 6 fixtures per new shape, each with the arithmetic in a comment.

**Needs:** TW-101, TW-103

### TW-302 · M · Dangling copper and acute angles

Report track ends that touch nothing, and track junctions sharper than 90 degrees, as warnings with their own codes.

**Done when:** Warnings are listed separately and do not fail the scorer; fixtures for each.

### TW-303 · M · Via stacking rules

Limits on how many vias may stack at one point and which span combinations are legal for a stack-up.

**Done when:** Rules come from the board; fixtures cover legal and illegal stacks.

### TW-304 · M · Stack-up model

Describe dielectric layers, laminations and which spans can be drilled together; the hole-clearance rule uses laminations instead of span overlap.

**Done when:** SPEC §4.6 updated; existing fixtures still pass.

**Needs:** TW-303

### TW-305 · XL · Incremental design-rule check

Re-check only what an edit touches, keeping the rest of the report, for the router's inner loop and live checking in the viewer.

**Done when:** After any sequence of 10,000 random edits the incremental report equals a full check; budget B06 (p99 under 1 ms per single-track edit on the full board) is measured.

**Needs:** TW-112

### TW-306 · M · Violation detail

Measured gap, required gap and the exact closest points for every pairwise violation.

**Done when:** Closest points match a slow reference to within 1 nm on 1,000 random violations.

### TW-307 · L · Parallel full check

Split the board by layer and by area across threads with a deterministic merge.

**Done when:** Report identical to the single-threaded check; budget B05 (20 ms on 4 threads) is met or the gap is documented with a profile.

### TW-308 · M · Parallel connectivity

Connectivity across threads with a deterministic union order.

**Done when:** Results identical to single-threaded; budget B07 (4 ms) is met or the gap documented.

### TW-309 · M · Clearance to board cut-outs and slots

Edge clearance against internal cut-outs from polygon outlines.

**Done when:** Fixtures with copper near a slot.

**Needs:** TW-104

### TW-310 · M · Differential pair checks

Pair gap, uncoupled length and skew.

**Done when:** Fixtures for each pair rule.

**Needs:** TW-106

### TW-311 · S · Rule waivers

Mark a specific violation as accepted, by stable id, so the scorer can ignore it on hand-made boards (never on suite boards).

**Done when:** Waived violations are listed but do not fail; the suite refuses waivers.

### TW-312 · M · Checker property tests

Random boards built to be legal with known margins, then nudged by exact amounts.

**Done when:** On 100,000 random cases the checker flags exactly the nudged pairs.

## M4. Routing search space

The router does not exist. These tasks build what it searches over.

### TW-401 · L · Obstacle model per layer

Turn each layer's copper, keep-outs and edge into obstacles inflated by the clearance plus half the routing width, for each net class.

**Done when:** For any point, the model says blocked exactly when a track of that class centred there would break a rule, checked against the DRC on 1,000,000 random points.

**Needs:** TW-109

### TW-402 · L · Shape-based free-space representation

Represent free space as polygons or trapezoids per layer that update when copper is added or removed.

**Done when:** Adding then removing every reference track leaves the representation identical to the start.

**Needs:** TW-401

### TW-403 · M · Via candidate sites

Enumerate where a via of each allowed span could legally go, kept up to date as copper changes.

**Done when:** Every candidate passes the DRC when a via is placed there alone.

**Needs:** TW-401

### TW-404 · M · Pin escape analysis

For each pad, the legal directions and layers to leave it, accounting for neighbours.

**Done when:** Pads with no escape are reported before routing starts.

**Needs:** TW-401

### TW-405 · L · Global routing grid

A coarse grid of tiles with capacity per layer and direction, for planning before detailed routing.

**Done when:** Capacity estimates are within 10% of the real number of tracks a tile can hold on 20 sampled tiles.

**Needs:** TW-110

### TW-406 · L · Global router

Assign each connection a corridor of tiles and layers, minimising overflow.

**Done when:** On the full board, total overflow is zero for at least 95% of suite boards.

**Needs:** TW-405

### TW-407 · M · Cost model

Wire length, vias, layer preference, congestion history and keep-out proximity, with weights in one place.

**Done when:** Costs documented in SPEC §7 and tuned by a reproducible experiment script.

### TW-408 · M · Congestion maps for the viewer

Export the global grid's demand and capacity for display.

**Done when:** Viewer shows a heat map layer.

**Needs:** TW-406, TW-1108

## M5. Detailed routing

The core of the project.

### TW-501 · XL · Router search state and cost map

Build the per-run state: obstacle model, free space, via sites, cost map, and the bookkeeping to add and remove a net's copper cheaply.

**Done when:** `ShapeRouter::route` gets past state construction on every suite board in under 10% of the B01 time budget.

**Needs:** TW-401, TW-402, TW-403

### TW-502 · M · Net ordering

Order nets by difficulty: short and constrained first, matched groups together, power nets early.

**Done when:** Order is deterministic; an experiment shows it beats random order on completion rate across the suite.

**Needs:** TW-110

### TW-503 · XL · Single-net path search

Best-first search from a pin to the net's existing copper, any-angle or 45-degree segments, through layer changes at via sites.

**Done when:** Routes all 2-layer suite boards with no other nets in the way; every result passes the DRC.

**Needs:** TW-501

### TW-504 · L · Multi-pin nets

Grow a connecting tree pin by pin, reusing existing copper of the net.

**Done when:** All multi-pin nets of the small profile route on an otherwise empty board.

**Needs:** TW-503

### TW-505 · L · Corner and segment clean-up

Merge collinear segments, remove zig-zags, and pull paths tight while staying legal.

**Done when:** Wire length drops by at least 5% on the medium profile with no new violations.

**Needs:** TW-503

### TW-506 · M · Pad entry rules

Enter pads straight or at allowed angles, never across another pin.

**Done when:** Fixtures check entry angles on dense pin rows.

**Needs:** TW-503

### TW-507 · L · Search speed

Pruning, admissible heuristics and early exit so the search stays fast on 20 layers.

**Done when:** Single-net search median under 2 ms on the full board.

**Needs:** TW-503

### TW-508 · M · Width per class

Route each net at its class width; use wider tracks where space allows for power nets.

**Done when:** Power nets on the suite route at least at class width with no violations.

**Needs:** TW-503

### TW-509 · M · Collect routed copper

Turn the router state into tracks and vias for scoring, with stable ordering.

**Done when:** The same seed gives byte-identical TWB output.

**Needs:** TW-501, TW-202

### TW-510 · L · Complete the 2-layer suite

Make every 2-layer suite board pass.

**Done when:** `tw suite` reports 300/300 on 2-layer boards.

**Needs:** TW-504, TW-701

### TW-511 · L · Complete the 4-layer suite

Make every 4-layer suite board pass.

**Done when:** 380/380 on 4-layer boards.

**Needs:** TW-510, TW-601

### TW-512 · XL · Complete the 6 to 16 layer suite

Make every 6 to 16 layer suite board pass.

**Done when:** 300/300 on those boards.

**Needs:** TW-511

### TW-513 · XL · Complete the full-size boards

Make all 20 full-size boards pass within budget B01.

**Done when:** 20/20 full boards pass; B01 measured on the reference machine.

**Needs:** TW-512, TW-901

### TW-514 · M · Fixed and locked copper

Respect tracks and vias marked fixed in the problem; never move them.

**Done when:** Boards with pre-routed nets keep those nets byte for byte.

**Needs:** TW-509

### TW-515 · M · Partial results

When time runs out, return the best legal partial routing, never an illegal one.

**Done when:** With a 1-second limit on the full board the result has zero violations.

**Needs:** TW-509

### TW-516 · L · Any-angle versus 45-degree modes

Make the angle policy a setting with both modes passing the suite.

**Done when:** Suite passes in both modes.

**Needs:** TW-503

## M6. Vias and layers

### TW-601 · L · Via placement and layer assignment

Choose layers per connection and place vias of legal spans, preferring short spans.

**Done when:** Every via in routed suite boards uses a legal span and passes the DRC.

**Needs:** TW-403, TW-503

### TW-602 · M · Blind and buried via policy

Respect stack-up rules about which spans exist and their cost.

**Done when:** Boards with restricted span sets route without illegal vias.

**Needs:** TW-304, TW-601

### TW-603 · M · Via minimisation pass

After routing, remove vias that a single-layer path could replace.

**Done when:** Via count drops on the medium profile with no new violations.

**Needs:** TW-601

### TW-604 · M · Via-in-pad

Allow vias inside pads where the board says so.

**Done when:** Fixtures and a generator option for boards that need it.

**Needs:** TW-601

### TW-605 · M · Layer direction preference

Prefer one direction per layer without forbidding the other.

**Done when:** Measured reduction in vias on the large profile.

**Needs:** TW-407

### TW-606 · L · Fan-out of dense parts

Escape-route grid-array style pin fields to inner layers in a regular pattern before general routing.

**Done when:** A generator profile with dense pin fields; fan-out completes on all of them.

**Needs:** TW-404, TW-601

### TW-607 · M · Via stacking and staggering

Stack or stagger vias when a connection must change several layers.

**Done when:** Stacks obey TW-303; fixtures for both.

**Needs:** TW-303, TW-601

### TW-608 · S · Via size per class

Different via sizes per net class.

**Done when:** Power vias are larger where the class says so.

**Needs:** TW-601

### TW-609 · M · Layer balance

Spread wiring so no layer is far fuller than the others.

**Done when:** Layer usage within 25% of the mean on the full board.

**Needs:** TW-601

### TW-610 · M · Return-path awareness

Keep fast nets adjacent to reference layers where the stack-up defines them.

**Done when:** Fast nets avoid layers marked unsuitable.

**Needs:** TW-304

### TW-611 · L · Layer-change cost tuning

Tune via costs per span against completion and wire length.

**Done when:** Reproducible experiment with results in docs/notes.

**Needs:** TW-601, TW-407

### TW-612 · S · Via statistics

Count vias by span and per net in `tw route` output.

**Done when:** Numbers match a manual count on the tiny board.

**Needs:** TW-601

## M7. Rip-up and retry

Finishing the last few connections on a crowded board is the hard part.

### TW-701 · XL · Negotiated rip-up and retry

Let nets share space at a rising cost per pass, ripping up and rerouting until no two nets claim the same copper.

**Done when:** Completion on the medium profile rises from the first-pass number to 100% on at least 95% of seeds.

**Needs:** TW-503, TW-407

### TW-702 · L · Targeted rip-up

For each unrouted connection, find the cheapest set of nets to move and reroute them.

**Done when:** Closes the last 1% of connections on large boards where TW-701 stalls.

**Needs:** TW-701

### TW-703 · M · Congestion history

Remember where nets fought in earlier passes and raise the cost there.

**Done when:** History makes passes converge faster on the large profile.

**Needs:** TW-701

### TW-704 · M · Oscillation detection

Notice when the same nets keep trading places and break the cycle.

**Done when:** No suite board runs more than the pass limit because of a cycle.

**Needs:** TW-701

### TW-705 · L · Push and shove

Move neighbouring tracks aside within their own corridors instead of ripping them up.

**Done when:** Measured drop in rip-ups on the large profile.

**Needs:** TW-505, TW-701

### TW-706 · M · Pass scheduling

Decide when to switch from global to detailed, and from negotiation to targeted rip-up.

**Done when:** Documented policy; total time on the large profile improves.

**Needs:** TW-702

### TW-707 · M · Deterministic tie-breaking

Every choice in rip-up and retry breaks ties the same way.

**Done when:** Same seed and thread count give byte-identical output.

**Needs:** TW-701

### TW-708 · L · Hard-case corpus

Collect suite boards and generated variants where routing struggles, with their reference solutions.

**Done when:** A `hard` profile of 100 boards; numbers tracked in results.

**Needs:** TW-701

### TW-709 · M · Progress reporting

Report connections made, overflow and pass number while routing.

**Done when:** Shown by `tw route` and streamed to the viewer.

**Needs:** TW-701

### TW-710 · M · Time limit enforcement

Stop cleanly at the time limit with a legal result.

**Done when:** Never exceeds the limit by more than 1%.

**Needs:** TW-515

### TW-711 · L · Dense-board generator profile

Generate boards near the edge of routability (shrink the grid until the reference barely fits).

**Done when:** A profile whose reference is denser than any suite board; the router's completion on it is tracked.

**Needs:** TW-708

### TW-712 · M · Rip-up cost study

Compare rip-up strategies on the hard corpus.

**Done when:** Notes with numbers in docs/notes.

**Needs:** TW-708

### TW-713 · M · Memory use during negotiation

Keep per-pass state bounded on the full board.

**Done when:** Budget B10 (4 GiB peak) holds through all passes.

**Needs:** TW-1305

### TW-714 · S · Unrouted report

List which connections failed and why (no escape, blocked by keep-out, out of time).

**Done when:** Shown by `tw route` and in suite JSON.

**Needs:** TW-701

## M8. Length matching

### TW-801 · L · Length matching

Add meanders to short members of each group until the group's spread is within tolerance.

**Done when:** All matched groups on routed suite boards pass with no new violations.

**Needs:** TW-503

### TW-802 · M · Meander shapes

Trombone and sawtooth patterns with spacing set by the class clearance.

**Done when:** Each shape has fixtures checked by the DRC.

**Needs:** TW-801

### TW-803 · M · Space finding for meanders

Find free space alongside a track to grow a meander, moving neighbours if needed.

**Done when:** Meanders fit on the large profile without rip-up in at least 90% of groups.

**Needs:** TW-801, TW-705

### TW-804 · M · Length-aware routing

Route group members with a target length from the start, not just afterwards.

**Done when:** Fewer meanders needed on the large profile.

**Needs:** TW-801

### TW-805 · S · Length report

Per group: target, spread, tolerance, worst member.

**Done when:** Shown by `tw route` and in suite JSON.

**Needs:** TW-801

### TW-806 · M · Via lengths in matching

Count via barrel length per span from the stack-up (format version 2).

**Done when:** SPEC §5.3 updated; scorer fixtures cover vias in length.

**Needs:** TW-304

### TW-807 · M · Differential pair skew matching

Match the two halves of a pair locally, near the mismatch.

**Done when:** Pair skew within tolerance on generated pair boards.

**Needs:** TW-106, TW-801

### TW-808 · M · Budget B09

Make full-board length matching meet 60 seconds.

**Done when:** B09 measured on the reference machine.

**Needs:** TW-801

### TW-809 · S · Tolerance edge fixtures

Groups exactly at tolerance and one nanometre over, after meandering.

**Done when:** Scorer and router agree at the boundary.

**Needs:** TW-801

### TW-810 · M · Length matching in the viewer

Show group spread and highlight members.

**Done when:** Viewer lists groups with live spread.

**Needs:** TW-801, TW-1106

## M9. Parallelism and performance

### TW-901 · XL · Parallel routing

Route independent regions on separate threads, with a deterministic merge.

**Done when:** 4 threads route the full board at least 2.5x faster than 1 thread, with identical output.

**Needs:** TW-501, TW-707

### TW-902 · L · Region partitioning

Split the board into regions with few crossing connections, adapting as routing goes.

**Done when:** Crossing connections under 5% on the full board.

**Needs:** TW-406

### TW-903 · M · Thread-safe obstacle updates

Concurrent reads with batched writes to the obstacle model.

**Done when:** Stress test with 4 threads shows no lost updates against a single-threaded replay.

**Needs:** TW-402

### TW-904 · M · Allocation discipline

Arenas and reuse in the search to keep the allocator out of the hot path.

**Done when:** Allocation count per routed net cut by 10x, measured.

**Needs:** TW-503

### TW-905 · M · Profiling harness

One command profiles a routing run and saves a flame graph.

**Done when:** Documented in README; used to justify each optimisation.

### TW-906 · L · Cache-friendly layouts

Store hot geometry in structure-of-arrays form.

**Done when:** Measured speed-up on single-net search.

**Needs:** TW-507

### TW-907 · M · Determinism across thread counts

The same seed gives the same board for a fixed thread count, run after run.

**Done when:** 100 repeated runs of the medium board give one fingerprint per thread count.

**Needs:** TW-901

### TW-908 · M · Budget B02 and B03

Medium board under 30 s; 4-layer suite median under 2 s.

**Done when:** Measured on the reference machine.

**Needs:** TW-901

### TW-909 · L · Budget B01

Full board under 600 s on 4 threads, passing.

**Done when:** Measured on the reference machine.

**Needs:** TW-513

### TW-910 · M · Regression tracking

Store bench results per commit and flag slow-downs over 10%.

**Done when:** A script compares two results files.

## M10. Generator and suite

The generator, suite runner and reference self-check are done. These extend them.

### TW-1001 · M · Rect pads and mixed parts in the generator

Generate parts with rows of rect pads, grid-array pin fields and mixed sizes.

**Done when:** New profiles; the reference passes the scorer on 1,000 seeds.

**Needs:** TW-101

### TW-1002 · M · Diagonal reference routes

Let the reference use 45-degree segments so the router cannot rely on axis-aligned structure.

**Done when:** Reference passes on 1,000 seeds.

### TW-1003 · M · Non-uniform pitch

Mix pitches and track widths in one board.

**Done when:** Reference passes; DRC margins documented.

### TW-1004 · M · Pairs in the generator

Generate differential pairs with matched reference routes.

**Done when:** Reference passes pair checks.

**Needs:** TW-106

### TW-1005 · S · Generator statistics

Print density and how close neighbours are to the minimum gap.

**Done when:** Shown by `tw gen`.

### TW-1006 · M · Problem perturbation

Move pads slightly off the hidden grid while keeping the reference legal, so grid-snapping routers fail.

**Done when:** Reference passes on perturbed boards.

### TW-1007 · L · Suite version 2

A second suite including the new shapes, frozen with pinned fingerprints.

**Done when:** 1,000 boards; reference self-check 1,000/1,000.

**Needs:** TW-1001, TW-1002, TW-1006

### TW-1008 · S · Suite JSON schema

Document the result file format.

**Done when:** Schema in docs; a test validates output against it.

### TW-1009 · M · Suite sharding

Run part of the suite per machine and merge results.

**Done when:** Merged results equal a single run.

### TW-1010 · M · Per-board time limits in the suite

Give each board a limit scaled by size so B04 stays meaningful.

**Done when:** Documented limits; suite JSON records time per board.

## M11. Viewer

The viewer draws a board with layers, keep-outs, pads, vias, ratsnest lines and violation markers. It is slow on the full board.

### TW-1101 · M · Layer stack and visibility presets

Quick buttons for outer layers, inner layers, one layer only.

**Done when:** Presets work with keyboard shortcuts.

### TW-1102 · M · Measurement tool

Click two points to see distance, and clearance between two objects.

**Done when:** Distances match the DRC's numbers.

**Needs:** TW-306

### TW-1103 · M · Violation navigator

Step through violations with zoom-to and detail.

**Done when:** Detail shows measured and required gaps.

**Needs:** TW-306

### TW-1104 · L · Culling and level of detail

Draw only what is on screen, batch by layer, and simplify when zoomed out.

**Done when:** Budget B11 (16.7 ms p95 while panning the full board) passes in `scripts/viewer-perf.mjs`.

### TW-1105 · M · Off-screen rendering in a worker

Render tiles in a worker with an offscreen canvas.

**Done when:** Main thread stays responsive while loading the full board.

**Needs:** TW-1104

### TW-1106 · M · Net picking and highlighting

Click to select a net; highlight its copper across layers.

**Done when:** Picking is correct within 1 pixel at all zoom levels.

### TW-1107 · S · Ratsnest as spanning trees

Draw unrouted connections as a minimum spanning tree per net.

**Done when:** Matches a reference spanning tree on the tiny board.

### TW-1108 · M · Heat maps

Show density and congestion maps from the router.

**Done when:** Toggle in the side panel.

**Needs:** TW-408

### TW-1109 · M · Side-by-side compare

Show the router's result next to the reference solution.

**Done when:** Synced pan and zoom.

### TW-1110 · L · Editing

Move, add and delete tracks and vias with live incremental checking.

**Done when:** Every edit is checked within one frame on the full board.

**Needs:** TW-305

### TW-1111 · M · Accessibility pass

Keyboard navigation, labels, contrast.

**Done when:** Checked with an automated audit and by hand.

### TW-1112 · S · Load from file

Open a TWB file from disk in the viewer.

**Done when:** Round-trips with save.

**Needs:** TW-202

## M12. Server and command line

### TW-1201 · M · Board upload and download API

POST a TWB file, get it back, list loaded boards.

**Done when:** API tests; size limit enforced.

**Needs:** TW-201

### TW-1202 · S · Command-line help and errors

Consistent flags, `--help` per command, exit codes.

**Done when:** Snapshot tests of help text.

### TW-1203 · L · Routing from the viewer

Start, watch and stop a routing run from the browser with live progress.

**Done when:** Progress streams to the viewer; stop returns a legal partial board.

**Needs:** TW-709, TW-515

### TW-1204 · M · Route command options

Seeds, time limits, thread counts, angle mode, from the command line.

**Done when:** Documented and tested.

**Needs:** TW-509

### TW-1205 · S · JSON output for every command

`--json` on gen, drc, route.

**Done when:** Schemas documented.

### TW-1206 · M · Batch mode

Route a directory of TWB files and write results.

**Done when:** Results match one-at-a-time runs.

**Needs:** TW-202

## M13. Budgets, benchmarks and verification

The bench runner and budgets file are done.

### TW-1301 · M · Linux verification

Build and run every test and runner on the reference Linux machine and record the numbers.

**Done when:** Results committed under results/ with machine details.

### TW-1302 · S · Bench repeatability

Report spread across runs, not just the median.

**Done when:** Bench JSON includes min, median and max.

### TW-1303 · M · Budget gate

A script that fails if any measurable budget regresses.

**Done when:** Used before merging performance work.

**Needs:** TW-910

### TW-1304 · M · Independent checker

A second, slow, separately written rule checker used to cross-check the main one on random boards.

**Done when:** Agrees with `drc::check` on 100,000 random boards.

### TW-1305 · M · Peak memory measurement

Measure peak resident memory on Linux for budget B10.

**Done when:** `tw bench` reports B10 when routing exists.

### TW-1306 · L · Whole-suite timing

Time the full suite route-and-score for budget B04.

**Done when:** B04 measured on the reference machine.

**Needs:** TW-513

### TW-1307 · S · Results page

A static page summarising suite and budget results.

**Done when:** Generated from results JSON.

## M14. Advanced routing

Features real boards need once the suite passes.

### TW-1401 · L · Teardrops

Add tapered copper where tracks meet pads and vias, without breaking clearance.

**Done when:** Teardrops pass the DRC on the full board.

**Needs:** TW-103

### TW-1402 · L · Route in rule areas

Respect tighter rules inside areas under fine-pitch parts.

**Done when:** Generated boards with rule areas route and pass.

**Needs:** TW-107

### TW-1403 · M · Keep-out avoidance margin

Prefer to stay away from keep-outs and edges when space allows.

**Done when:** Measured average margin rises with no completion loss.

**Needs:** TW-407

### TW-1404 · L · Power net routing

Route power nets as wide tracks or pours, with current-based width rules.

**Done when:** Power nets meet width rules on generated boards.

**Needs:** TW-105, TW-508

### TW-1405 · M · Test point access

Leave a probe-sized landing on chosen nets.

**Done when:** Generated boards with test point demands pass.

**Needs:** TW-503

### TW-1406 · XL · Differential pair routing

Route pairs together at the coupled gap, splitting only around obstacles.

**Done when:** Generated pair boards pass gap and skew checks.

**Needs:** TW-106, TW-503, TW-807

### TW-1407 · L · Bus routing

Route groups of parallel signals as a bundle with regular spacing.

**Done when:** Generated bus boards route with even spacing.

**Needs:** TW-503

### TW-1408 · M · Route clean-up for manufacturing

Remove slivers, tiny jogs and unnecessary vias at the end.

**Done when:** Clean-up never adds violations; measured reduction in segments.

**Needs:** TW-505

### TW-1409 · L · Interactive routing helpers

Route one net from the viewer with push and shove.

**Done when:** Hand-routing a net in the viewer never creates a violation.

**Needs:** TW-705, TW-1110

### TW-1410 · M · Design-intent constraints

Per-net maximum length, maximum vias and allowed layers.

**Done when:** Router respects them on generated boards.

**Needs:** TW-601

## M15. Manufacturing output

### TW-1501 · M · Drill table export

List holes by size and span in a plain text drill format.

**Done when:** Counts match the board.

### TW-1502 · L · Layer artwork export

Write each copper layer as vector artwork in an open, documented format.

**Done when:** Rasterising the artwork matches a raster of the board model within one pixel at 10 µm.

### TW-1503 · M · Artwork rasteriser

A simple rasteriser to check exported artwork against the board.

**Done when:** Used by TW-1502's check.

### TW-1504 · S · Bill of layers

Report copper used per layer and per net class.

**Done when:** Numbers match the board.

### TW-1505 · M · Panel output

Step and repeat a board onto a panel with spacing.

**Done when:** Panel passes edge rules.

**Needs:** TW-104

### TW-1506 · S · Output manifest

One file listing every output with checksums.

**Done when:** Written by an `export` command.

**Needs:** TW-1501
