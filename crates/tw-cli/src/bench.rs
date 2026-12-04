//! Budget runner. Reads budgets/budgets.json, measures what can be
//! measured, and reports every budget as MET, MISSED, BLOCKED,
//! NOT ELIGIBLE or INDICATIVE (SPEC §8).

use crate::args::Args;
use crate::json::Json;
use crate::jsonparse::{self, Value};
use crate::suite::write_file;
use std::time::Instant;
use tw_core::{drc, score};
use tw_gen::profile;

struct Budget {
    id: String,
    name: String,
    limit: f64,
    unit: String,
    task: Option<String>,
    measured_by: Option<String>,
}

fn load(path: &str) -> Result<Vec<Budget>, String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let v = jsonparse::parse(&src).map_err(|e| format!("{path}: {e}"))?;
    let arr = v.get("budgets").and_then(Value::as_arr).ok_or("budgets: missing array")?;
    arr.iter()
        .map(|b| {
            Ok(Budget {
                id: b.get("id").and_then(Value::as_str).ok_or("budget without id")?.to_string(),
                name: b.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                limit: b.get("limit").and_then(Value::as_f64).ok_or("budget without limit")?,
                unit: b.get("unit").and_then(Value::as_str).unwrap_or("").to_string(),
                task: b.get("task").and_then(Value::as_str).map(str::to_string),
                measured_by: b.get("measured_by").and_then(Value::as_str).map(str::to_string),
            })
        })
        .collect()
}

fn median_ms(runs: usize, mut f: impl FnMut()) -> f64 {
    let mut v: Vec<f64> = (0..runs)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

pub fn run(a: &Args) -> Result<(), String> {
    let budgets = load(&a.str_or("budgets", "budgets/budgets.json"))?;
    let p = crate::profile_arg(&Args::parse(["tw", "x", "--profile", &a.str_or("profile", "full")].into_iter().map(String::from))?)?;
    let seed: u64 = a.num("seed", 1)?;
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let eligible_scale = p == profile::FULL;
    let reference_machine = cores == 4;

    eprintln!("generating {} board, seed {seed} ...", p.name);
    let g = tw_gen::generate(&p, seed).map_err(|e| e.to_string())?;
    let solved = &g.solved;

    // Only these two can run today; both use the reference copper as the
    // routed board, which is legal and complete.
    let mut measured: Vec<(&str, f64)> = Vec::new();
    measured.push(("B05", median_ms(9, || {
        let r = drc::check(solved);
        assert!(r.is_clean());
    })));
    measured.push(("B07", median_ms(9, || {
        let c = score::connectivity(solved);
        assert_eq!(c.made, c.total);
    })));

    println!("budgets on profile {} ({} layers, {} connections), {cores} cores", p.name, p.layers, p.connections);
    if !eligible_scale {
        println!("NOT ELIGIBLE: budgets count only on the full profile");
    } else if !reference_machine {
        println!("INDICATIVE: this machine has {cores} cores, the reference machine has 4");
    }
    let mut met = 0;
    let mut j = Json::default();
    j.open_obj();
    j.kv_str("profile", p.name);
    j.kv_int("cores", cores as i64);
    j.key("results");
    j.open_arr();
    for b in &budgets {
        let m = measured.iter().find(|(id, _)| *id == b.id).map(|x| x.1);
        let (value, status) = match (m, &b.task) {
            (None, _) if b.measured_by.is_some() => ("-".to_string(), format!("SEE {}", b.measured_by.as_deref().unwrap_or(""))),
            (Some(v), _) => {
                let ok = v <= b.limit;
                let s = if !eligible_scale {
                    "NOT ELIGIBLE".to_string()
                } else if !reference_machine {
                    format!("INDICATIVE ({})", if ok { "under" } else { "over" })
                } else if ok {
                    met += 1;
                    "MET".to_string()
                } else {
                    "MISSED".to_string()
                };
                (format!("{v:.1} {}", b.unit), s)
            }
            (None, Some(t)) => ("-".to_string(), format!("BLOCKED ({t})")),
            (None, None) => ("-".to_string(), "NOT MEASURED".to_string()),
        };
        println!("  {:<4} {:<58} limit {:>6} {:<3}  measured {:<12} {}", b.id, b.name, b.limit, b.unit, value, status);
        j.open_obj();
        j.kv_str("id", &b.id);
        j.kv_num("limit", b.limit);
        if let Some(v) = m {
            j.kv_num("measured", v);
        }
        j.kv_str("status", &status);
        j.close_obj();
    }
    j.close_arr();
    j.kv_int("met", met);
    j.close_obj();
    println!("met {met} / {}", budgets.len());
    if let Some(path) = a.get("json") {
        write_file(path, &j.out)?;
    }
    Ok(())
}
