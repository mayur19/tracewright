# Tracewright

Tracewright is an autorouter for printed circuit boards. You give it a
board with the parts already placed. It draws every connection as copper
tracks across the layers and comes back with a board that passes every
design rule:
- spacing between nets and track widths per net class;
- via sizes, rings and hole spacing, including blind and buried vias;
- keep-out areas and distance from the board edge;
- groups of fast signals whose lengths have to agree within 0.1 mm.

Routing a dense board by hand takes days. The free tools tend to give up
on the last few connections once a board gets crowded, and that last few
percent is the whole job.

**This is an early starter.** The board model, the rule checker, the
scorer, the board generator, the suite runner, the budgets and a viewer
are in place. The router itself, which is the bulk of the work, is not
written yet. The plan is in [docs/TASKS.md](docs/TASKS.md) (155 tasks),
and the rules are in [docs/SPEC.md](docs/SPEC.md).

## Where things stand

| Area | Done | Pending |
|---|---|---|
| Board model and geometry (SPEC §1–2) | integer-nanometre model, exact distance tests in 128-bit integers, copper flattening and bucket grid | rect and rotated pads, arcs, polygon outlines, pours, pairs, rule areas, fast approximate geometry (TW-101 to TW-112) |
| Design-rule checker (SPEC §4) | every version 1 rule; 20 hand-worked fixtures, all passing | incremental checking, parallel checking, stack-ups, new shapes, violation detail (TW-301 to TW-312) |
| Scorer (SPEC §5) | connections, shorts, matched groups, rules; 6 hand-worked fixtures | pair skew and gap (TW-106, TW-310) |
| Generator and suite (SPEC §6) | seeded, routes first then strips; five profiles up to 20 layers and 10,000 connections; fixed 1,000-board suite; fingerprints pinned | rect pads, diagonal and off-grid references, pairs, suite version 2 (TW-1001 to TW-1010) |
| TWB file format (SPEC §3) | tokenizer with line and column errors | reader, canonical writer, fuzzing, streaming, exchange formats (TW-201 to TW-210) |
| Router (SPEC §7) | interface and stubs | search space, single-net search, multi-pin nets, vias, rip-up and retry, length matching, parallel routing (TW-401 to TW-910) |
| Viewer (SPEC §9) | canvas viewer: layers, pads, vias, tracks, keep-outs, ratsnest, violations, pan and zoom | culling for the full board, picking, editing, heat maps, routing from the browser (TW-1101 to TW-1112, TW-1203) |
| Budgets (SPEC §8) | budgets file, `tw bench`, viewer frame-time script | everything that needs the router (TW-1301 to TW-1307) |
| Manufacturing output | – | drill table, layer artwork, panels (TW-1501 to TW-1506) |

### The bars, today

| Bar | How to run | Result |
|---|---|---|
| Router on the 1,000-board suite (every connection made, zero rule violations, matched groups within 0.1 mm) | `tw suite` | **0 / 1,000** (blocked by TW-502; 0 of 1,165,678 connections made) |
| Generator self-check: reference solutions on the same suite | `tw suite --reference` | 1,000 / 1,000 (all 1,165,678 connections made, 29,979 groups matched, zero violations) |
| Lossless TWB round trip over the suite | `tw roundtrip` | **0 / 1,000** (blocked by TW-202) |
| Rule checker against hand-worked fixtures | `cargo test` | 20 / 20 |
| Scorer against hand-worked fixtures | `cargo test` | 6 / 6 |
| Budgets (full profile, 4 cores) | `tw bench`, `node scripts/viewer-perf.mjs` | **0 / 11 met** |

The budgets:

| | Budget | Limit | Now |
|---|---|---|---|
| B01 | route the full board (20 layers, 10,000 connections), passing | 600 s | blocked (TW-501) |
| B02 | route a medium board (8 layers, 2,000 connections), passing | 30 s | blocked |
| B03 | median over 20 four-layer suite boards | 2 s | blocked |
| B04 | route and score the whole suite | 3 h | blocked (TW-1306) |
| B05 | full rule check of the routed full board, 4 threads | 20 ms | about 40–190 ms single-threaded on a busy laptop |
| B06 | incremental check after moving one track, p99 | 1 ms | blocked (TW-305) |
| B07 | connectivity of the routed full board, 4 threads | 4 ms | about 12 ms single-threaded |
| B08 | write then read the full board as TWB | 250 ms | blocked (TW-201) |
| B09 | length-match every group on the full board | 60 s | blocked (TW-801) |
| B10 | router peak memory on the full board | 4 GiB | blocked (TW-1305) |
| B11 | viewer frame time while panning the full board, p95 | 16.7 ms | about 40 ms |

Budgets count only on the full profile and the 4-core reference machine.
Smaller runs print NOT ELIGIBLE, and runs on other machines print
INDICATIVE. The B05, B07 and B11 numbers above came from a 10-core laptop
that was busy with other work, so treat them as rough.

### How the boards are made

Every suite board is known to be routable, because the generator routes
it first and strips the copper afterwards (SPEC §6):
- **Reference routing:** it lays straight runs, L-shapes and Z-shapes on a
  hidden 0.25 mm grid, with blind and buried vias between neighbouring
  layers.
- **Pads:** it puts pads at the ends.
- **Net classes:** it makes some nets power nets with wider tracks, and
  groups fast nets of equal length.
- **Keep-outs:** it drops keep-outs into space the reference left empty.

Everything sits exactly at the minimum spacing, so the reference passes
with nothing to spare. The router never sees the reference, the grid or
the preferred directions.

## Stack

- **Rust** (2021 edition, standard library only) for the engine.
  - `tw-core`: model, geometry, rule checker, scorer.
  - `tw-gen`: generator and suite.
  - `tw-route`: router.
  - `tw-format`: TWB.
  - `tw-cli`: the `tw` command and the local web server.
- **TypeScript** for the board viewer: plain DOM and a 2D canvas,
  compiled with `tsc`. There are no frameworks.
- **Playwright with Chrome** for the viewer frame-time budget.
- No database, no network access and no GPU needed. Everything runs
  offline on a 4-core Linux machine.

## Running it

```sh
cargo build --release
cargo test --release

./target/release/tw gen --profile full --seed 1     # one 20-layer board
./target/release/tw drc --profile small --seed 3    # rule check
./target/release/tw suite --reference               # generator self-check
./target/release/tw suite                           # the router (0 for now)
./target/release/tw roundtrip                       # TWB round trip
./target/release/tw bench                           # budgets

npx tsc -p web/tsconfig.json                        # build the viewer
./target/release/tw serve                           # http://127.0.0.1:8740/
node scripts/viewer-perf.mjs                        # B11, with the server running
```

`make bars` runs the suite, the self-check, the round trip and the bench
in one go and writes JSON results to `results/`.

## Layout

```
crates/tw-core     board model, geometry, rule checker, scorer
crates/tw-gen      generator, profiles, the 1,000-board suite
crates/tw-route    the router (stubs)
crates/tw-format   TWB tokenizer (done), reader and writer (stubs)
crates/tw-cli      the tw command, suite runner, bench, web server
web/               the viewer
budgets/           budgets.json
scripts/           viewer-perf.mjs
docs/              SPEC.md, TASKS.md
```

## Licence

MIT. See [LICENSE](LICENSE).
