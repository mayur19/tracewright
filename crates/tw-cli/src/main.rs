//! `tw`: generate boards, check them, score the suite, run the budgets
//! and serve the board viewer.

mod args;
mod bench;
mod boardjson;
mod json;
mod jsonparse;
mod serve;
mod suite;

use args::Args;
use std::time::Instant;
use tw_core::{drc, fingerprint, score};
use tw_gen::profile;

const HELP: &str = "tw: Tracewright command line

  tw gen --profile tiny|small|medium|large|full --seed N
        generate one board and print its size and fingerprint
  tw drc --profile P --seed N [--stripped]
        run the design-rule checker on a generated board
  tw route --profile P --seed N
        route a generated board with the real router and score it
  tw suite [--boards 1000] [--threads 4] [--reference] [--json FILE]
        score the router on the standard suite (--reference scores the
        generator's own solutions instead, as a self-check)
  tw roundtrip [--boards 1000]
        lossless TWB write/read round trip over the suite
  tw bench [--profile full] [--json FILE]
        measure the budgets in budgets/budgets.json
  tw serve [--addr 127.0.0.1:8740] [--web web]
        serve the board viewer
";

fn main() {
    let args = match Args::parse(std::env::args()) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}\n\n{HELP}");
            std::process::exit(2);
        }
    };
    let r = match args.cmd.as_str() {
        "gen" => cmd_gen(&args),
        "drc" => cmd_drc(&args),
        "route" => cmd_route(&args),
        "suite" => suite::run(&args),
        "roundtrip" => suite::roundtrip(&args),
        "bench" => bench::run(&args),
        "serve" => serve::run(&args),
        "help" | "--help" | "-h" => {
            print!("{HELP}");
            Ok(())
        }
        other => Err(format!("unknown command {other:?}\n\n{HELP}")),
    };
    if let Err(e) = r {
        eprintln!("tw: {e}");
        std::process::exit(1);
    }
}

pub fn profile_arg(a: &Args) -> Result<profile::Profile, String> {
    let name = a.str_or("profile", "small");
    profile::by_name(&name).ok_or_else(|| format!("unknown profile {name:?}"))
}

fn cmd_gen(a: &Args) -> Result<(), String> {
    let p = profile_arg(a)?;
    let seed: u64 = a.num("seed", 1)?;
    let t = Instant::now();
    let g = tw_gen::generate(&p, seed).map_err(|e| e.to_string())?;
    let el = t.elapsed().as_secs_f64();
    let b = &g.solved;
    println!("board        {}", b.name);
    println!("layers       {}", b.layers);
    println!("size         {:.2} x {:.2} mm", b.outline.width() as f64 / 1e6, b.outline.height() as f64 / 1e6);
    println!("nets         {}", b.nets.len());
    println!("pads         {}", b.pads.len());
    println!("connections  {}", b.connection_count());
    println!("keep-outs    {}", b.keepouts.len());
    println!("groups       {} ({} nets)", b.groups.len(), b.groups.iter().map(|g| g.nets.len()).sum::<usize>());
    println!("reference    {} tracks, {} vias", b.tracks.len(), b.vias.len());
    println!("fingerprint  problem {:016x}  solved {:016x}", fingerprint::board(&g.problem()), fingerprint::board(b));
    println!("generated in {:.3} s", el);
    Ok(())
}

fn cmd_drc(a: &Args) -> Result<(), String> {
    let p = profile_arg(a)?;
    let seed: u64 = a.num("seed", 1)?;
    let g = tw_gen::generate(&p, seed).map_err(|e| e.to_string())?;
    let b = if a.flag("stripped") { g.problem() } else { g.solved };
    let t = Instant::now();
    let r = drc::check(&b);
    println!("{} violations in {:.3} s", r.violations.len(), t.elapsed().as_secs_f64());
    for v in r.violations.iter().take(20) {
        println!("  {:<15} layer {:?} at ({}, {}) {:?} {:?}", v.rule.code(), v.layer, v.at.x, v.at.y, v.a, v.b);
    }
    Ok(())
}

fn cmd_route(a: &Args) -> Result<(), String> {
    use tw_route::Router;
    let p = profile_arg(a)?;
    let seed: u64 = a.num("seed", 1)?;
    let g = tw_gen::generate(&p, seed).map_err(|e| e.to_string())?;
    let problem = g.problem();
    let opts = tw_route::RouteOptions { threads: a.num("threads", 4)?, ..Default::default() };
    let routed = tw_route::ShapeRouter.route(&problem, &opts).map_err(|e| e.to_string())?;
    let s = score::score(&routed.apply(&problem));
    println!("connections {}/{}  violations {}  groups {}/{}  {}", s.connections_made, s.connections_total, s.drc.violations.len(), s.groups_ok(), s.groups.len(), if s.passed() { "PASS" } else { "FAIL" });
    Ok(())
}
