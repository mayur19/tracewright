// Board viewer. Draws one board from /api/board on a 2D canvas with
// pan and zoom, a layer list, unrouted connections and rule violations.
//
// Not built yet (see docs/TASKS.md): culling and level of detail for the
// full board (TW-1104), picking and highlighting a net (TW-1106), live
// routing progress (TW-1203), editing (TW-1110).

type Pad = [net: number, x: number, y: number, d: number, drill: number, from: number, to: number];
type Track = [net: number, layer: number, ax: number, ay: number, bx: number, by: number, w: number];
type ViaT = [net: number, x: number, y: number, d: number, drill: number, from: number, to: number];
type KeepoutT = [x0: number, y0: number, x1: number, y1: number, from: number, to: number, kind: number];

interface Violation { rule: string; layer: number | null; x: number; y: number; a: string; b?: string }

interface BoardData {
  name: string;
  layers: number;
  outline: [number, number, number, number];
  classes: { name: string; width: number; clearance: number }[];
  nets: [string, number][];
  pads: Pad[];
  tracks: Track[];
  vias: ViaT[];
  keepouts: KeepoutT[];
  groups: { name: string; tolerance: number; nets: number[] }[];
  violations?: Violation[];
}

const $ = <T extends HTMLElement>(id: string): T => {
  const el = document.getElementById(id);
  if (!el) throw new Error(`missing #${id}`);
  return el as T;
};

const canvas = $<HTMLCanvasElement>("board");
const ctx = canvas.getContext("2d")!;
const statusEl = $("status");

let board: BoardData | null = null;
let visible: boolean[] = [];
let scale = 1e-5; // pixels per nanometre
let ox = 0;
let oy = 0;

function layerColour(l: number, n: number): string {
  const hue = Math.round((l / Math.max(1, n)) * 300);
  return `hsl(${hue} 70% 55%)`;
}

function fit(): void {
  if (!board) return;
  const [x0, y0, x1, y1] = board.outline;
  const w = canvas.clientWidth;
  const h = canvas.clientHeight;
  scale = 0.92 * Math.min(w / (x1 - x0), h / (y1 - y0));
  ox = (w - (x1 - x0) * scale) / 2 - x0 * scale;
  oy = (h + (y1 - y0) * scale) / 2 + y0 * scale;
}

// Board y grows upwards; canvas y grows downwards.
const sx = (x: number): number => ox + x * scale;
const sy = (y: number): number => oy - y * scale;

function draw(): void {
  const dpr = window.devicePixelRatio || 1;
  const w = canvas.clientWidth;
  const h = canvas.clientHeight;
  if (canvas.width !== w * dpr || canvas.height !== h * dpr) {
    canvas.width = w * dpr;
    canvas.height = h * dpr;
  }
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, w, h);
  if (!board) return;
  const b = board;
  const [x0, y0, x1, y1] = b.outline;
  ctx.fillStyle = "#16301f";
  ctx.fillRect(sx(x0), sy(y1), (x1 - x0) * scale, (y1 - y0) * scale);

  if ($<HTMLInputElement>("show-keepouts").checked) {
    for (const [kx0, ky0, kx1, ky1, from, to, kind] of b.keepouts) {
      if (!anyVisible(from, to)) continue;
      ctx.fillStyle = kind === 0 ? "rgba(220,60,60,0.18)" : "rgba(220,180,60,0.18)";
      ctx.strokeStyle = kind === 0 ? "rgba(220,60,60,0.7)" : "rgba(220,180,60,0.7)";
      ctx.fillRect(sx(kx0), sy(ky1), (kx1 - kx0) * scale, (ky1 - ky0) * scale);
      ctx.strokeRect(sx(kx0), sy(ky1), (kx1 - kx0) * scale, (ky1 - ky0) * scale);
    }
  }

  ctx.lineCap = "round";
  // Bottom layers first so the top layer ends up on top.
  for (let l = b.layers - 1; l >= 0; l--) {
    if (!visible[l]) continue;
    ctx.strokeStyle = layerColour(l, b.layers);
    ctx.globalAlpha = 0.85;
    for (const [, layer, ax, ay, bx, by, tw] of b.tracks) {
      if (layer !== l) continue;
      ctx.lineWidth = Math.max(1, tw * scale);
      ctx.beginPath();
      ctx.moveTo(sx(ax), sy(ay));
      ctx.lineTo(sx(bx), sy(by));
      ctx.stroke();
    }
  }
  ctx.globalAlpha = 1;

  for (const [, x, y, d, drill, from, to] of b.vias) {
    if (!anyVisible(from, to)) continue;
    disc(x, y, d / 2, "#c9c9c9");
    disc(x, y, drill / 2, "#0d0f12");
  }
  for (const [, x, y, d, drill, from, to] of b.pads) {
    if (!anyVisible(from, to)) continue;
    disc(x, y, d / 2, drill > 0 ? "#d9b44a" : "#c98f3a");
    if (drill > 0) disc(x, y, drill / 2, "#0d0f12");
  }

  if ($<HTMLInputElement>("show-ratsnest").checked && b.tracks.length === 0) {
    drawRatsnest(b);
  }
  if ($<HTMLInputElement>("show-violations").checked) {
    ctx.strokeStyle = "#ff3b3b";
    ctx.lineWidth = 2;
    for (const v of b.violations ?? []) {
      ctx.beginPath();
      ctx.arc(sx(v.x), sy(v.y), 8, 0, Math.PI * 2);
      ctx.stroke();
    }
  }
}

function anyVisible(from: number, to: number): boolean {
  for (let l = from; l <= to; l++) if (visible[l]) return true;
  return false;
}

function disc(x: number, y: number, r: number, fill: string): void {
  ctx.fillStyle = fill;
  ctx.beginPath();
  ctx.arc(sx(x), sy(y), Math.max(0.75, r * scale), 0, Math.PI * 2);
  ctx.fill();
}

// Straight lines joining each net's pads in order. A minimum spanning
// tree per net is TW-1107.
function drawRatsnest(b: BoardData): void {
  const byNet = new Map<number, Pad[]>();
  for (const p of b.pads) {
    const list = byNet.get(p[0]) ?? [];
    list.push(p);
    byNet.set(p[0], list);
  }
  ctx.strokeStyle = "rgba(255,255,255,0.35)";
  ctx.lineWidth = 1;
  ctx.beginPath();
  for (const pads of byNet.values()) {
    for (let i = 1; i < pads.length; i++) {
      const a = pads[i - 1]!;
      const c = pads[i]!;
      ctx.moveTo(sx(a[1]), sy(a[2]));
      ctx.lineTo(sx(c[1]), sy(c[2]));
    }
  }
  ctx.stroke();
}

function showFacts(b: BoardData): void {
  const mm = (v: number): string => (v / 1e6).toFixed(2);
  const pins = new Map<number, number>();
  for (const p of b.pads) pins.set(p[0], (pins.get(p[0]) ?? 0) + 1);
  let connections = 0;
  for (const n of pins.values()) connections += n - 1;
  const facts: [string, string][] = [
    ["size", `${mm(b.outline[2] - b.outline[0])} × ${mm(b.outline[3] - b.outline[1])} mm`],
    ["layers", String(b.layers)],
    ["nets", String(b.nets.length)],
    ["pads", String(b.pads.length)],
    ["connections", String(connections)],
    ["tracks", String(b.tracks.length)],
    ["vias", String(b.vias.length)],
    ["keep-outs", String(b.keepouts.length)],
    ["matched groups", String(b.groups.length)],
  ];
  const dl = $("facts");
  dl.replaceChildren();
  for (const [k, v] of facts) {
    const dt = document.createElement("dt");
    dt.textContent = k;
    const dd = document.createElement("dd");
    dd.textContent = v;
    dl.append(dt, dd);
  }
  const ol = $("violations");
  ol.replaceChildren();
  for (const v of (b.violations ?? []).slice(0, 200)) {
    const li = document.createElement("li");
    li.textContent = `${v.rule} ${v.a}${v.b ? " / " + v.b : ""}`;
    li.addEventListener("click", () => {
      scale = Math.max(scale, 2e-4);
      ox = canvas.clientWidth / 2 - v.x * scale;
      oy = canvas.clientHeight / 2 + v.y * scale;
      draw();
    });
    ol.append(li);
  }
}

function buildLayerList(b: BoardData): void {
  visible = Array.from({ length: b.layers }, () => true);
  const box = $("layers");
  box.replaceChildren();
  for (let l = 0; l < b.layers; l++) {
    const label = document.createElement("label");
    const cb = document.createElement("input");
    cb.type = "checkbox";
    cb.checked = true;
    cb.addEventListener("change", () => {
      visible[l] = cb.checked;
      draw();
    });
    const sw = document.createElement("span");
    sw.className = "swatch";
    sw.style.background = layerColour(l, b.layers);
    label.append(cb, sw, document.createTextNode(` L${l + 1}`));
    box.append(label);
  }
}

async function load(): Promise<void> {
  const profile = $<HTMLSelectElement>("profile").value;
  const seed = $<HTMLInputElement>("seed").value;
  const view = $<HTMLSelectElement>("view").value;
  statusEl.textContent = "loading…";
  const t0 = performance.now();
  const res = await fetch(`/api/board?profile=${encodeURIComponent(profile)}&seed=${encodeURIComponent(seed)}&view=${encodeURIComponent(view)}`);
  if (!res.ok) {
    statusEl.textContent = `error ${res.status}`;
    return;
  }
  board = (await res.json()) as BoardData;
  buildLayerList(board);
  showFacts(board);
  fit();
  draw();
  statusEl.textContent = `${board.name} · ${(performance.now() - t0).toFixed(0)} ms`;
}

async function route(): Promise<void> {
  const res = await fetch("/api/route");
  const body = (await res.json()) as { error?: string };
  statusEl.textContent = body.error ?? `status ${res.status}`;
}

let drag: { x: number; y: number } | null = null;
canvas.addEventListener("mousedown", (e) => (drag = { x: e.clientX, y: e.clientY }));
window.addEventListener("mouseup", () => (drag = null));
window.addEventListener("mousemove", (e) => {
  if (!drag) return;
  ox += e.clientX - drag.x;
  oy += e.clientY - drag.y;
  drag = { x: e.clientX, y: e.clientY };
  draw();
});
canvas.addEventListener(
  "wheel",
  (e) => {
    e.preventDefault();
    const k = Math.exp(-e.deltaY * 0.0015);
    const r = canvas.getBoundingClientRect();
    const mx = e.clientX - r.left;
    const my = e.clientY - r.top;
    ox = mx - (mx - ox) * k;
    oy = my - (my - oy) * k;
    scale *= k;
    draw();
  },
  { passive: false },
);
window.addEventListener("resize", draw);
for (const id of ["show-ratsnest", "show-keepouts", "show-violations"]) $(id).addEventListener("change", draw);
$("load").addEventListener("click", () => void load());
$("route").addEventListener("click", () => void route());
void load();
