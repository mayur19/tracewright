//! Local HTTP server for the board viewer (SPEC §9). Standard library
//! only; one thread per connection.

use crate::args::Args;
use crate::boardjson;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use tw_core::drc;
use tw_gen::profile;

pub fn run(a: &Args) -> Result<(), String> {
    let addr = a.str_or("addr", "127.0.0.1:8740");
    let web = PathBuf::from(a.str_or("web", "web"));
    let l = TcpListener::bind(&addr).map_err(|e| format!("{addr}: {e}"))?;
    println!("viewer on http://{addr}/");
    for s in l.incoming() {
        let Ok(s) = s else { continue };
        let web = web.clone();
        std::thread::spawn(move || {
            let _ = handle(s, &web);
        });
    }
    Ok(())
}

fn query(q: &str, k: &str) -> Option<String> {
    q.split('&').find_map(|kv| {
        let (a, b) = kv.split_once('=')?;
        (a == k).then(|| b.to_string())
    })
}

fn respond(s: &mut TcpStream, code: u16, ctype: &str, body: &[u8]) -> std::io::Result<()> {
    let reason = match code {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        501 => "Not Implemented",
        _ => "Error",
    };
    write!(s, "HTTP/1.1 {code} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len())?;
    s.write_all(body)
}

fn error(s: &mut TcpStream, code: u16, msg: &str) -> std::io::Result<()> {
    let body = format!("{{\"error\":{}}}", crate::json::escape(msg));
    respond(s, code, "application/json", body.as_bytes())
}

fn handle(mut s: TcpStream, web: &Path) -> std::io::Result<()> {
    let mut r = BufReader::new(s.try_clone()?);
    let mut line = String::new();
    r.read_line(&mut line)?;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h == "\r\n" || h == "\n" {
            break;
        }
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");
    let (path, q) = target.split_once('?').unwrap_or((target, ""));
    if method != "GET" {
        return error(&mut s, 405, "use GET");
    }
    match path {
        "/" => file(&mut s, &web.join("index.html"), "text/html; charset=utf-8"),
        "/style.css" => file(&mut s, &web.join("style.css"), "text/css"),
        "/app.js" => file(&mut s, &web.join("dist/app.js"), "text/javascript"),
        "/api/board" => {
            let pname = query(q, "profile").unwrap_or_else(|| "small".into());
            let Some(p) = profile::by_name(&pname) else {
                return error(&mut s, 400, "unknown profile");
            };
            let Ok(seed) = query(q, "seed").unwrap_or_else(|| "1".into()).parse::<u64>() else {
                return error(&mut s, 400, "seed must be a number");
            };
            let g = match tw_gen::generate(&p, seed) {
                Ok(g) => g,
                Err(e) => return error(&mut s, 400, &e.to_string()),
            };
            let b = if query(q, "view").as_deref() == Some("solved") { g.solved.clone() } else { g.problem() };
            let report = drc::check(&b);
            respond(&mut s, 200, "application/json", boardjson::board(&b, Some(&report)).as_bytes())
        }
        "/api/route" => error(&mut s, 501, "not implemented: routing from the viewer (TW-1203)"),
        _ => error(&mut s, 404, "not found"),
    }
}

fn file(s: &mut TcpStream, p: &Path, ctype: &str) -> std::io::Result<()> {
    match std::fs::read(p) {
        Ok(b) => respond(s, 200, ctype, &b),
        Err(_) => error(s, 404, &format!("missing {} (run `make web`)", p.display())),
    }
}
