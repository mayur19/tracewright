# Tracewright specification

This is the contract the code is held to. The design-rule checker
(`tw-core::drc`) and the scorer (`tw-core::score`) are the executable
form of §4 and §5; where this text and those modules disagree, fix
whichever one is wrong and add a fixture that shows it.

## 1. Units and numbers

- **Coordinates and lengths** are signed 64-bit integers in nanometres.
  1 mm = 1,000,000. The board must fit within ±1 m of the origin.
- **Distances** are never rounded. Comparisons square both sides and
  work in 128-bit integers, so a gap exactly equal to a minimum is
  legal, and one nanometre less is a violation.
- **Track lengths** for length matching are the only floating-point
  values: each segment's Euclidean length is summed in `f64` and the
  total per net is rounded to the nearest nanometre (§5.3).
- **Layers** are numbered from 0 (top) to `layers - 1` (bottom). A
  board has 2 to 32 copper layers; the generator makes 2 to 20.

## 2. Board model

A board has:
- an **outline**, an axis-aligned rectangle;
- **rules** (§4) and **net classes**, each with a minimum track width
  and a clearance;
- **nets**, each in one class;
- **pads**: circles with a net, a diameter, a drill (0 for a surface
  pad) and a layer span. Plated pads usually span every layer; surface
  pads sit on one outer layer;
- **tracks**: straight segments with round ends, on one layer, with a
  width;
- **vias**: plated holes with a diameter, a drill and a layer span. A
  span that reaches neither outer layer is buried; one that reaches one
  outer layer is blind;
- **keep-outs**: rectangles on a layer span, either *no copper* or
  *no via*;
- **matched groups**: sets of nets whose routed lengths must agree within
  a tolerance.

A *problem* is a board with no tracks or vias. The router's job is to add
tracks and vias so that the board scores as passing (§5).

Format version 1 has circular pads only. Rectangular and rounded-rect
pads, arcs, copper pours and differential pairs are planned (see
TASKS.md, milestones M1 and M3) and will each come with new fixtures.

## 3. TWB: the board text format

TWB is a plain-text, S-expression style format. It must round-trip every
board without loss (§3.4).

### 3.1 Tokens (done)

- `(` and `)`
- **atoms**: runs of `A-Z a-z 0-9 - _ . + : /`
- **strings**: double-quoted, with escapes `\"`, `\\` and `\n`
- `#` starts a comment that runs to the end of the line
- whitespace is space, tab, carriage return and newline

Any other character is an error reported with its line and column.
Columns count Unicode scalar values from 1.

### 3.2 Grammar (TW-201)

```
board     = "(" "twb" "1" name outline layers rules class* net* pad* track* via* keepout* group* ")"
name      = "(" "name" STRING ")"
outline   = "(" "outline" INT INT INT INT ")"
layers    = "(" "layers" INT ")"
rules     = "(" "rules" "(" "via" INT INT ")" "(" "annular" INT ")" "(" "hole" INT ")" "(" "edge" INT ")" ")"
class     = "(" "class" STRING "(" "width" INT ")" "(" "clearance" INT ")" ")"
net       = "(" "net" STRING INT ")"                 # name, class index
pad       = "(" "pad" INT INT INT INT INT INT INT ")" # net x y diameter drill from to
track     = "(" "track" INT INT INT INT INT INT INT ")" # net layer ax ay bx by width
via       = "(" "via" INT INT INT INT INT INT INT ")"   # net x y diameter drill from to
keepout   = "(" "keepout" ("copper" | "via") INT INT INT INT INT INT ")"  # x0 y0 x1 y1 from to
group     = "(" "group" STRING INT "(" "nets" INT* ")" ")"   # name, tolerance
```

INT is an optional `-` followed by decimal digits, with no leading zeros
except `0` itself, fitting in a signed 64-bit integer.

### 3.3 Canonical form (TW-202)

The writer emits exactly one canonical text for each board:
- sections in the grammar's order and objects in board order;
- one object per line, two-space indent, a single space between tokens;
- `\n` line ends and a final newline;
- no comments.

### 3.4 The round-trip bar

For every board in the suite, with its reference copper in place:
1. `read(write(b)) == b`, field for field, and
2. `write(read(write(b))) == write(b)`, byte for byte.

`tw roundtrip` runs this over all 1,000 boards and reports how many
pass.

## 4. Design rules

A board is legal when the checker reports nothing. Rules are checked in
this order and the report is sorted by rule, then by the items involved,
so the same board always gives the same report.

### 4.1 References and layer ranges

Every object must refer to an existing net, every net to an existing
class, and every span must satisfy `from <= to < layers`. If any
reference is broken, the check reports `bad-reference` or `layer-range`
and stops, because the remaining rules would be meaningless.

### 4.2 Track width

Each track must be at least its net class's width (`track-width`).

### 4.3 Via size

Each via's diameter and drill must be at least the board minimums
(`via-size`).

### 4.4 Annular ring

For every via and every plated pad, `(diameter - drill) / 2` must be at
least `annular_min` (`annular-ring`). The comparison is done as
`diameter - drill >= 2 * annular_min` to stay in integers.

### 4.5 Edge clearance

All copper must stay at least `edge_clearance` inside the outline. For a
track this means both end caps; for a pad or via its whole circle
(`edge-clearance`).

### 4.6 Hole clearance

Two drilled holes whose layer spans overlap must keep an edge-to-edge
gap of at least `hole_clearance`, whatever their nets
(`hole-clearance`). Holes whose spans do not overlap are drilled in
different laminations and do not interact. That is what allows stacked
buried vias.

### 4.7 Copper clearance

On every layer, copper of two different nets must keep an edge-to-edge
gap of at least the larger of the two nets' class clearances
(`clearance`). Copper of the same net may touch or overlap. Shapes are
exact: a track is a segment with round ends of radius `width / 2`; pads
and vias are circles.

### 4.8 Keep-outs

- A *no copper* keep-out may not overlap any copper on its layers.
- A *no via* keep-out may not overlap any via whose span shares a layer
  with it. Tracks may cross it.

Touching the boundary is allowed; overlapping it by any amount is not
(`keepout`).

## 5. Scoring

`score(board)` reports four things. A board **passes** only if all four
are perfect.

### 5.1 Connections

Two copper shapes are *joined* when they share a layer and their
edge-to-edge gap is zero or less. Pads and vias are present on every
layer of their span, which is how vias carry a connection between
layers. A net with `k` pads needs `k - 1` connections. If its pads fall
into `c` joined islands, it has made `k - c`. A board passes only when
every connection is made.

### 5.2 Shorts

An island holding pads of two or more nets is a short. Shorts are also
clearance violations, but they are counted separately so a bad router
shows up clearly.

### 5.3 Length matching

A net's length is the sum of its track segment lengths, rounded to the
nearest nanometre. Via barrels are not counted in version 1. A group
passes when every member net is fully connected and the longest member
minus the shortest is at most the group's tolerance.

### 5.4 Rules

The design-rule report (§4) must be empty.

## 6. Generator and suite

`tw-gen` makes boards that are known to be routable by routing them
first:
1. On a hidden grid with pitch 0.25 mm, it lays out each connection as a
   straight run, an L (one via) or a Z (two vias), and sometimes adds a
   branch to a third pad. Even layers run along x and odd layers along
   y. Vias are blind or buried, spanning two adjacent layers.
2. It places pads at the ends: plated through pads, or surface pads on
   the top layer for some single-layer connections.
3. It puts 10% of nets in the *power* class (0.15 mm tracks) and 20% in
   the *fast* class. Fast nets with equal reference lengths are put into
   matched groups of 2 to 8, with a tolerance of 0.1 mm.
4. It drops keep-outs into areas the reference copper left empty.
5. The copper it laid down is the *reference solution*. The router never
   sees it.

All sizes on the grid are chosen so that neighbouring objects sit exactly
at the minimum gaps. For example, a power track next to a pad has a gap of
exactly 0.1 mm. The reference solution therefore passes the checker with
nothing to spare.

The router is not told the pitch, the preferred directions or the
reference solution, and may route any legal way.

### 6.1 Profiles

| profile | layers | connections | board size |
|---|---|---|---|
| tiny | 2 | 24 | 9.5 mm |
| small | 4 | 400 | 28.75 mm |
| medium | 8 | 2,000 | 50.75 mm |
| large | 14 | 5,000 | 69 mm |
| full | 20 | 10,000 | 90.25 mm |

### 6.2 The standard suite

1,000 boards from one fixed seed, board `i` from `suite_board(i)`:
- 300 boards on 2 layers
- 380 on 4 layers
- 200 on 6 to 10 layers
- 100 on 12 to 16 layers
- 20 full-size boards

1,165,678 connections in all. `tw suite --reference` scores the reference
solutions and must report 1,000 / 1,000. `tw suite` scores the router.

### 6.3 Determinism

The generator uses its own random number generator and integer
arithmetic only, so a profile and seed give the same board on every
machine. Fingerprints of three boards are pinned in
`crates/tw-gen/tests/pinned.rs`.

## 7. Router (planned)

The router is the bulk of the remaining work. The intended shape:
- **Search space (TW-501):** a gridless, shape-based cost map per layer,
  built from the obstacles the rules imply: other nets' copper inflated
  by clearance plus half the track width, keep-outs and the edge.
- **Net order (TW-502):** short and constrained nets first; matched groups
  routed together.
- **Single-net search (TW-503 to TW-508):** A*-style search over the
  visibility graph of inflated obstacles, with 45-degree and any-angle
  segments, multi-pin nets as connecting trees built pin by pin, and
  layer changes through via candidates.
- **Vias (TW-601 to TW-612):** layer assignment that respects span rules,
  blind and buried vias, via-in-pad where allowed, and via minimisation.
- **Rip-up and retry (TW-701 to TW-714):** negotiated congestion, where
  shared space gets more expensive each pass until no two nets want the
  same copper, plus targeted rip-up for the last stubborn connections.
- **Length matching (TW-801 to TW-810):** meander insertion on the short
  members of each group, without breaking any rule.
- **Parallelism (TW-901 to TW-910):** partitioning, speculative routing
  of independent regions, and deterministic merge, so a run with 4
  threads gives the same board every time.

A routed board is judged only by §5. The router's output must also be
deterministic for a given seed and thread count (TW-907).

## 8. Budgets

The budgets are in `budgets/budgets.json`. They count only:
- on the **full profile** (20 layers, 10,000 connections), and
- on the **reference machine**: 4 cores, 16 GB, Linux, no GPU.

Where routing is involved, the result must also pass the scorer. `tw
bench` reports each budget as MET, MISSED, BLOCKED (with the task that
unblocks it), NOT ELIGIBLE (wrong profile) or INDICATIVE (wrong core
count). B11 is measured in Chrome by `scripts/viewer-perf.mjs`.

## 9. Viewer and API

`tw serve` binds to 127.0.0.1 and serves:
- `GET /`, `/app.js` and `/style.css`: the viewer;
- `GET /api/board?profile=P&seed=N&view=problem|solved`: the board as
  JSON, with its design-rule report;
- `GET /api/route`: 501 until routing from the viewer exists (TW-1203).

In the board JSON, objects are compact arrays in the field order given in
§3.2.
