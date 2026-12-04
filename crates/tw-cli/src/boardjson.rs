//! Board and report as JSON for the viewer.

use crate::json::Json;
use tw_core::drc::Report;
use tw_core::spatial::ItemRef;
use tw_core::Board;

fn item(j: &mut Json, r: &ItemRef) {
    let s = match r {
        ItemRef::Pad(i) => format!("pad:{i}"),
        ItemRef::Track(i) => format!("track:{i}"),
        ItemRef::Via(i) => format!("via:{i}"),
    };
    j.str(&s);
}

pub fn board(b: &Board, report: Option<&Report>) -> String {
    let mut j = Json::default();
    j.open_obj();
    j.kv_str("name", &b.name);
    j.kv_int("layers", b.layers as i64);
    j.key("outline");
    j.open_arr();
    for v in [b.outline.min.x, b.outline.min.y, b.outline.max.x, b.outline.max.y] {
        j.int(v);
    }
    j.close_arr();
    j.key("classes");
    j.open_arr();
    for c in &b.classes {
        j.open_obj();
        j.kv_str("name", &c.name);
        j.kv_int("width", c.width);
        j.kv_int("clearance", c.clearance);
        j.close_obj();
    }
    j.close_arr();
    j.key("nets");
    j.open_arr();
    for n in &b.nets {
        j.open_arr();
        j.str(&n.name);
        j.int(n.class as i64);
        j.close_arr();
    }
    j.close_arr();
    // Compact arrays: [net, x, y, diameter, drill, from, to]
    j.key("pads");
    j.open_arr();
    for p in &b.pads {
        j.open_arr();
        for v in [p.net as i64, p.at.x, p.at.y, p.diameter, p.drill, p.span.from as i64, p.span.to as i64] {
            j.int(v);
        }
        j.close_arr();
    }
    j.close_arr();
    // [net, layer, ax, ay, bx, by, width]
    j.key("tracks");
    j.open_arr();
    for t in &b.tracks {
        j.open_arr();
        for v in [t.net as i64, t.layer as i64, t.a.x, t.a.y, t.b.x, t.b.y, t.width] {
            j.int(v);
        }
        j.close_arr();
    }
    j.close_arr();
    // [net, x, y, diameter, drill, from, to]
    j.key("vias");
    j.open_arr();
    for w in &b.vias {
        j.open_arr();
        for v in [w.net as i64, w.at.x, w.at.y, w.diameter, w.drill, w.span.from as i64, w.span.to as i64] {
            j.int(v);
        }
        j.close_arr();
    }
    j.close_arr();
    // [x0, y0, x1, y1, from, to, kind]  kind 0 = no copper, 1 = no via
    j.key("keepouts");
    j.open_arr();
    for k in &b.keepouts {
        j.open_arr();
        let kind = match k.kind {
            tw_core::KeepoutKind::NoCopper => 0,
            tw_core::KeepoutKind::NoVia => 1,
        };
        for v in [k.rect.min.x, k.rect.min.y, k.rect.max.x, k.rect.max.y, k.span.from as i64, k.span.to as i64, kind] {
            j.int(v);
        }
        j.close_arr();
    }
    j.close_arr();
    j.key("groups");
    j.open_arr();
    for g in &b.groups {
        j.open_obj();
        j.kv_str("name", &g.name);
        j.kv_int("tolerance", g.tolerance);
        j.key("nets");
        j.open_arr();
        for &n in &g.nets {
            j.int(n as i64);
        }
        j.close_arr();
        j.close_obj();
    }
    j.close_arr();
    if let Some(r) = report {
        j.key("violations");
        j.open_arr();
        for v in &r.violations {
            j.open_obj();
            j.kv_str("rule", v.rule.code());
            j.key("layer");
            match v.layer {
                Some(l) => j.int(l as i64),
                None => j.raw("null"),
            }
            j.kv_int("x", v.at.x);
            j.kv_int("y", v.at.y);
            j.key("a");
            item(&mut j, &v.a);
            if let Some(b) = &v.b {
                j.key("b");
                item(&mut j, b);
            }
            j.close_obj();
        }
        j.close_arr();
    }
    j.close_obj();
    j.out
}
