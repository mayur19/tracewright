# Tracewright. Needs cargo (Rust 1.75+) and, for the viewer, Node 22 with tsc.

CARGO ?= cargo
TW = target/release/tw

.PHONY: all build test web bars suite reference roundtrip bench serve viewer-perf clean

all: build web

build:
	$(CARGO) build --release

test:
	$(CARGO) test --release

web:
	npx tsc -p web/tsconfig.json

# Every checkable bar in one go.
bars: build
	$(TW) suite --json results/suite.json
	$(TW) suite --reference --json results/suite-reference.json
	$(TW) roundtrip
	$(TW) bench --json results/bench.json

suite: build
	$(TW) suite --json results/suite.json

reference: build
	$(TW) suite --reference --json results/suite-reference.json

roundtrip: build
	$(TW) roundtrip

bench: build
	$(TW) bench --json results/bench.json

serve: build web
	$(TW) serve

viewer-perf:
	node scripts/viewer-perf.mjs

clean:
	$(CARGO) clean
	rm -rf web/dist results
