//! The standard 1,000-board suite (SPEC §6).

use crate::args::Args;
use crate::json::Json;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use tw_core::score;
use tw_gen::profile::{suite_board, SUITE_SIZE};
use tw_route::{RouteOptions, Router, ShapeRouter};

#[derive(Default, Clone)]
struct BoardResult {
    index: usize,
    name: String,
    layers: u8,
    connections_total: usize,
    connections_made: usize,
    violations: usize,
    groups_ok: usize,
    groups: usize,
    passed: bool,
    blocked: Option<String>,
}

fn par_map<T: Send>(n: usize, threads: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<(usize, T)>> = Mutex::new(Vec::with_capacity(n));
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n {
                    break;
                }
                let r = f(i);
                out.lock().unwrap().push((i, r));
            });
        }
    });
    let mut v = out.into_inner().unwrap();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

pub fn run(a: &Args) -> Result<(), String> {
    let n: usize = a.num("boards", SUITE_SIZE)?;
    let threads: usize = a.num("threads", 4)?;
    let reference = a.flag("reference");
    let t = Instant::now();
    let results = par_map(n.min(SUITE_SIZE), threads, |i| {
        let (p, seed) = suite_board(i);
        let mut r = BoardResult { index: i, layers: p.layers, ..Default::default() };
        let g = match tw_gen::generate(&p, seed) {
            Ok(g) => g,
            Err(e) => {
                r.blocked = Some(format!("generator: {e}"));
                return r;
            }
        };
        r.name = g.solved.name.clone();
        let board = if reference {
            g.solved.clone()
        } else {
            let problem = g.problem();
            // One thread per board here; the router's own threading is
            // measured by the bench, not the suite.
            let opts = RouteOptions { threads: 1, seed, ..Default::default() };
            match ShapeRouter.route(&problem, &opts) {
                Ok(routed) => routed.apply(&problem),
                Err(e) => {
                    r.blocked = Some(e.task.to_string());
                    problem
                }
            }
        };
        let s = score::score(&board);
        r.connections_total = s.connections_total;
        r.connections_made = s.connections_made;
        r.violations = s.drc.violations.len() + s.shorts;
        r.groups_ok = s.groups_ok();
        r.groups = s.groups.len();
        r.passed = s.passed();
        r
    });
    let passed = results.iter().filter(|r| r.passed).count();
    let made: usize = results.iter().map(|r| r.connections_made).sum();
    let total: usize = results.iter().map(|r| r.connections_total).sum();
    let gok: usize = results.iter().map(|r| r.groups_ok).sum();
    let gall: usize = results.iter().map(|r| r.groups).sum();
    let viol: usize = results.iter().map(|r| r.violations).sum();
    let mut blocked: BTreeMap<String, usize> = BTreeMap::new();
    for r in &results {
        if let Some(b) = &r.blocked {
            *blocked.entry(b.clone()).or_default() += 1;
        }
    }
    let mode = if reference { "reference solutions (self-check)" } else { "router" };
    println!("suite: {} boards, scoring {mode}", results.len());
    println!("  boards passing        {passed} / {}", results.len());
    println!("  connections made      {made} / {total}");
    println!("  rule violations       {viol}");
    println!("  matched groups ok     {gok} / {gall}");
    for (k, v) in &blocked {
        println!("  blocked by {k:<10} {v} boards");
    }
    println!("  elapsed               {:.1} s on {threads} threads", t.elapsed().as_secs_f64());
    if let Some(path) = a.get("json") {
        let mut j = Json::default();
        j.open_obj();
        j.kv_str("mode", if reference { "reference" } else { "router" });
        j.kv_int("boards", results.len() as i64);
        j.kv_int("passed", passed as i64);
        j.kv_int("connections_made", made as i64);
        j.kv_int("connections_total", total as i64);
        j.kv_int("violations", viol as i64);
        j.kv_int("groups_ok", gok as i64);
        j.kv_int("groups", gall as i64);
        j.key("results");
        j.open_arr();
        for r in &results {
            j.open_obj();
            j.kv_int("index", r.index as i64);
            j.kv_str("name", &r.name);
            j.kv_int("layers", r.layers as i64);
            j.kv_int("connections_made", r.connections_made as i64);
            j.kv_int("connections_total", r.connections_total as i64);
            j.kv_int("violations", r.violations as i64);
            j.kv_int("groups_ok", r.groups_ok as i64);
            j.kv_int("groups", r.groups as i64);
            j.kv_bool("passed", r.passed);
            if let Some(b) = &r.blocked {
                j.kv_str("blocked", b);
            }
            j.close_obj();
        }
        j.close_arr();
        j.close_obj();
        write_file(path, &j.out)?;
    }
    Ok(())
}

pub fn write_file(path: &str, s: &str) -> Result<(), String> {
    if let Some(dir) = std::path::Path::new(path).parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{path}: {e}"))?;
        }
    }
    std::fs::write(path, s).map_err(|e| format!("{path}: {e}"))
}

/// Lossless round trip over the suite's solved boards (SPEC §3.4).
pub fn roundtrip(a: &Args) -> Result<(), String> {
    let n: usize = a.num("boards", SUITE_SIZE)?;
    let threads: usize = a.num("threads", 4)?;
    let results = par_map(n.min(SUITE_SIZE), threads, |i| -> Result<(), String> {
        let (p, seed) = suite_board(i);
        let g = tw_gen::generate(&p, seed).map_err(|e| e.to_string())?;
        let b = g.solved;
        let text = tw_format::write(&b).map_err(|e| e.to_string())?;
        let back = tw_format::read(&text).map_err(|e| e.to_string())?;
        if back != b {
            return Err("board changed after write then read".into());
        }
        let again = tw_format::write(&back).map_err(|e| e.to_string())?;
        if again != text {
            return Err("second write differs from the first".into());
        }
        Ok(())
    });
    let ok = results.iter().filter(|r| r.is_ok()).count();
    let mut why: BTreeMap<String, usize> = BTreeMap::new();
    for e in results.iter().filter_map(|r| r.as_ref().err()) {
        *why.entry(e.clone()).or_default() += 1;
    }
    println!("round trip: {ok} / {} boards lossless", results.len());
    for (k, v) in why {
        println!("  {v:>5}  {k}");
    }
    Ok(())
}
