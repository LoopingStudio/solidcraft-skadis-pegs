//! Skådis Pegs: adds IKEA SKÅDIS pegboard pegs to a flat back face, and removes them again.
//!
//! Face frame: `n` is the outward normal (towards the board), `u` is the pegs' up, and `r` is their
//! right as seen facing the board (n × u). Each peg is an arm that goes through the board
//! (`board_gap` thick) and a lip that drops behind it, then fillets and an inner chamfer.

wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

use craft::plugin::commands;
use craft::plugin::log::{self, Level};
use craft::plugin::types::{FieldFailure, PluginError};
use exports::craft::plugin::entry::Guest;
use serde_json::{Value, json};

/// The arm sinks this far into the part, so the union is clean.
const EMBED: f64 = 0.5;
/// At most this many pegs per run (two commands each, within the 256 host calls).
const MAX_PEGS: usize = 40;
const EPS: f64 = 1e-6;

/// Feature names, in English and as the French versions of the plugin wrote them.
const PEG_NAMES: [&str; 2] = ["Skådis peg ", "Tenon Skådis "];
const LIP_NAMES: [&str; 2] = ["Skådis lip ", "Lèvre Skådis "];

struct Plugin;

struct Geo {
    pitch: f64,
    w: f64,
    h: f64,
    d: f64,
    e: f64,
    l: f64,
    rt: f64,
    rb: f64,
    ch: f64,
}

impl Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        std::panic::set_hook(Box::new(|p| log::log(Level::Error, &p.to_string())));
        let params: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
        match entry.as_str() {
            "add" => add(&params),
            "remove" => remove(&params),
            _ => Err(invalid("entry", format!("no entry `{entry}`"))),
        }
    }
}

fn num(p: &Value, key: &str, default: f64) -> f64 {
    p[key].as_f64().unwrap_or(default)
}

fn add(p: &Value) -> Result<String, PluginError> {
    let g = Geo {
        pitch: num(p, "pitch", 40.0),
        w: num(p, "width", 4.7),
        h: num(p, "arm_height", 6.5),
        d: num(p, "lip_drop", 6.5),
        e: num(p, "board_gap", 4.9),
        l: num(p, "lip_thickness", 5.1),
        rt: num(p, "top_fillet", 1.5),
        rb: num(p, "bottom_fillet", 2.35),
        ch: num(p, "lip_chamfer", 1.5),
    };
    let cols = num(p, "columns", 1.0);
    let rows = num(p, "rows", 2.0);
    let position = p["position"].as_str().unwrap_or("center");
    let margin = num(p, "top_margin", 6.0);
    let edge = num(p, "edge_offset", 0.0);
    if edge < 0.0 {
        return Err(invalid("edge_offset", "the edge offset can't be negative"));
    }
    let stagger = p["stagger"].as_bool().unwrap_or(true);

    // Columns and rows go in half steps: 1.5 columns is one column plus its neighbour 20 mm to the
    // side, whose holes are 20 mm lower (the staggered SKÅDIS grid).
    let half = |v: f64, field: &str| -> Result<usize, PluginError> {
        let k = 2.0 * (v - 1.0);
        if !(v >= 1.0) || (k - k.round()).abs() > 1e-9 {
            return Err(invalid(field, "1, 1.5, 2, 2.5… (in half steps)"));
        }
        Ok(k.round() as usize)
    };
    let ni = half(cols, "columns")?;
    let nj = half(rows, "rows")?;
    if !stagger && (ni % 2 == 1 || nj % 2 == 1) {
        return Err(invalid("stagger", "half columns and half rows need the staggered grid"));
    }
    // Grid places in half steps (i to the right, j downwards): staggered, those where i + j is
    // even; otherwise the square grid only.
    let grid: Vec<(usize, usize)> = (0..=ni)
        .flat_map(|i| (0..=nj).map(move |j| (i, j)))
        .filter(|&(i, j)| if stagger { (i + j) % 2 == 0 } else { i % 2 == 0 && j % 2 == 0 })
        // The half column goes right (facing the board) and the half row below, unless asked
        // otherwise: the grid is then flipped on that side.
        .map(|(i, j)| {
            let i = if p["half_column"].as_str() == Some("left") { ni - i } else { i };
            let j = if p["half_row"].as_str() == Some("above") { nj - j } else { j };
            (i, j)
        })
        .collect();
    let imax = grid.iter().map(|q| q.0).max().unwrap_or(0);
    let jmax = grid.iter().map(|q| q.1).max().unwrap_or(0);
    if imax < ni || jmax < nj {
        return Err(unsupported("the half column or half row has no hole: use at least 1.5 the other way too"));
    }
    if grid.len() > MAX_PEGS {
        return Err(invalid("columns", format!("at most {MAX_PEGS} pegs at a time ({} asked)", grid.len())));
    }
    if g.pitch < g.w + 1.0 {
        return Err(invalid("pitch", "the pitch must be larger than the peg width"));
    }
    if g.rb > g.w / 2.0 + EPS || g.rt > g.w / 2.0 + EPS {
        return Err(invalid("bottom_fillet", "a fillet can't be more than half the peg width"));
    }
    if g.rt + g.rb > g.h + EPS {
        return Err(invalid("top_fillet", "both fillets together are taller than the arm"));
    }
    if g.ch >= g.l.min(g.h + g.d) {
        return Err(invalid("lip_chamfer", "the chamfer must be smaller than the lip thickness"));
    }
    if stagger && ni > 0 && nj > 0 && g.pitch / 2.0 < g.w + 1.0 && g.pitch / 2.0 < g.h + g.d + 1.0 {
        return Err(invalid("stagger", "with this pitch, staggered pegs would touch their neighbours"));
    }
    if margin <= 0.0 && position != "point" {
        return Err(invalid("top_margin", "the top margin must be positive"));
    }

    // The picked face.
    let pick = p["face"].as_array().and_then(|a| a.first()).ok_or_else(|| invalid("face", "pick the back face"))?;
    let body = pick["body"].as_str().ok_or_else(|| invalid("face", "the pick is not a face of a body"))?;
    let index = pick["index"].as_u64().ok_or_else(|| invalid("face", "the pick is not a face"))?;

    let faces = run("model.faces", json!({"body": body}))?;
    let face = faces["faces"]
        .as_array()
        .and_then(|fs| fs.iter().find(|f| f["index"].as_u64() == Some(index)))
        .ok_or_else(|| invalid("face", format!("face {index} not found on {body}")))?;
    if face["surface_type"].as_str() != Some("plane") {
        return Err(unsupported("the face must be flat"));
    }
    let n = vec3(&face["plane_normal"]).ok_or_else(|| unsupported("the face has no normal"))?;
    if (n[0].abs() + n[1].abs() + n[2].abs() - 1.0).abs() > EPS {
        return Err(unsupported("the face must be square to X, Y or Z"));
    }
    let face_name = face["name"].as_str().unwrap_or_default().to_string();
    let point = vec3(&face["point"]).ok_or_else(|| unsupported("the face has no point"))?;

    // The pegs' frame on the face: `u` is their up, `r` their right facing the board. Without
    // rotation, up is +Z (+Y on a horizontal face); rotation turns it about the normal, clockwise
    // as seen facing the board.
    let u0 = if n[2].abs() > 0.5 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
    let r0 = cross(n, u0);
    let (u, r) = match p["rotation"].as_str().unwrap_or("0") {
        "90" => (r0, neg(u0)),
        "180" => (neg(u0), neg(r0)),
        "270" => (neg(r0), u0),
        _ => (u0, r0),
    };
    let s0 = dot(point, n);

    // The face's extent from its edges: across (along r) and up (along u).
    let edges = run("model.edges", json!({"body": body}))?;
    let (mut rmin, mut rmax, mut zmin, mut zmax) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for ed in edges["edges"].as_array().into_iter().flatten() {
        if face_name.is_empty() || !ed["name"].as_str().unwrap_or_default().contains(&face_name) {
            continue;
        }
        let pts: Vec<[f64; 3]> = ["start", "end", "mid"].iter().filter_map(|k| vec3(&ed[*k])).collect();
        if pts.len() != 3 || pts.iter().any(|q| (dot(*q, n) - s0).abs() > EPS) {
            continue;
        }
        for q in pts {
            rmin = rmin.min(dot(q, r));
            rmax = rmax.max(dot(q, r));
            zmin = zmin.min(dot(q, u));
            zmax = zmax.max(dot(q, u));
        }
    }
    if rmin > rmax {
        return Err(unsupported("couldn't find the face's edges"));
    }

    // Grid placement: `c` along r, `zt` (top of the peg) along u.
    let span = imax as f64 * g.pitch / 2.0;
    let height = jmax as f64 * g.pitch / 2.0;
    let click = vec3(&pick["point"]).unwrap_or(point);
    let c0 = match position {
        "left" => rmin + g.w / 2.0 + edge,
        "right" => rmax - span - g.w / 2.0 - edge,
        "point" => dot(click, r) - span / 2.0,
        _ => (rmin + rmax) / 2.0 - span / 2.0,
    };
    let zt0 = if position == "point" { dot(click, u) + (height + g.h) / 2.0 } else { zmax - margin };

    let world = |a: f64, b: f64, v: f64| {
        let k = s0 + a;
        [n[0] * k + r[0] * b + u[0] * v, n[1] * k + r[1] * b + u[1] * v, n[2] * k + r[2] * b + u[2] * v]
    };
    let tot = g.h + g.d;
    let (mut tops, mut bottoms, mut chamfers) = (Vec::new(), Vec::new(), Vec::new());
    let all: Vec<(f64, f64)> =
        grid.iter().map(|&(i, j)| (c0 + i as f64 * g.pitch / 2.0, zt0 - j as f64 * g.pitch / 2.0)).collect();

    // A peg is only added when its whole base lands on the face: its four corners (slightly
    // inset) and its centre. The others (off the face, over a hole or a notch) are skipped.
    let inset = 0.3;
    let mut points = Vec::new();
    for &(c, zt) in &all {
        let (b0, b1) = (c - g.w / 2.0 + inset, c + g.w / 2.0 - inset);
        let (z0, z1) = (zt - g.h + inset, zt - inset);
        for (b, z) in [(b0, z0), (b1, z0), (b0, z1), (b1, z1), (c, zt - g.h / 2.0)] {
            points.push(world(0.0, b, z));
        }
    }
    let classes = run("inspect.classify_points", json!({"body": body, "points": points}))?;
    let results = classes["results"].as_array().cloned().unwrap_or_default();
    let on_face = |q: usize| {
        results.get(q).is_some_and(|r| r["class"].as_str() == Some("on") && r["face"].as_str() == Some(face_name.as_str()))
    };
    let places: Vec<(f64, f64)> = all.iter().enumerate().filter(|(t, _)| (0..5).all(|q| on_face(t * 5 + q))).map(|(_, p)| *p).collect();
    let skipped = all.len() - places.len();
    if places.is_empty() {
        return Err(unsupported(&format!(
            "no peg lands fully on the face ({:.1} × {:.1} mm): move the grid or use fewer columns or rows",
            rmax - rmin,
            zmax - zmin
        )));
    }
    let mut features = Vec::new();
    let mut k = 0;
    for (c, zt) in places {
        k += 1;
        features.push(make_box(body, world(-EMBED, c - g.w / 2.0, zt - g.h), world(g.e, c + g.w / 2.0, zt), "join", &format!("Skådis peg {k}"))?);
        features.push(make_box(body, world(g.e, c - g.w / 2.0, zt - tot), world(g.e + g.l, c + g.w / 2.0, zt), "join", &format!("Skådis lip {k}"))?);
        for s in [-1.0, 1.0] {
            tops.push(world((g.e + g.l) / 2.0, c + s * g.w / 2.0, zt));
            bottoms.push(world(g.e / 2.0, c + s * g.w / 2.0, zt - g.h));
        }
        chamfers.push(world(g.e, c, zt - tot));
    }
    if g.rt > 0.0 {
        features.push(run("solid.fillet", json!({"edges": tops, "radius": g.rt, "name": "Skådis pegs - top fillets"}))?["feature"].clone());
    }
    if g.rb > 0.0 {
        features.push(run("solid.fillet", json!({"edges": bottoms, "radius": g.rb, "name": "Skådis pegs - bottom fillets"}))?["feature"].clone());
    }
    if g.ch > 0.0 {
        features.push(run("solid.chamfer", json!({"edges": chamfers, "distance": g.ch, "name": "Skådis pegs - lip chamfers"}))?["feature"].clone());
    }
    folder(features, "Skådis pegs")?;
    Ok(json!({"pegs": k, "body": body, "face": face_name, "columns": cols, "rows": rows, "stagger": stagger, "skipped": skipped}).to_string())
}

/// Puts the new features in a timeline folder.
fn folder(features: Vec<Value>, name: &str) -> Result<(), PluginError> {
    let ids: Vec<Value> = features.into_iter().filter(|f| !f.is_null()).collect();
    if !ids.is_empty() {
        run("timeline.group", json!({"name": name, "features": ids}))?;
    }
    Ok(())
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn neg(a: [f64; 3]) -> [f64; 3] {
    [-a[0], -a[1], -a[2]]
}

/// An axis-aligned box as one of the plugin's `solid.box` features placed it.
#[derive(Clone, Copy)]
struct Aabb {
    mn: [f64; 3],
    mx: [f64; 3],
}

impl Aabb {
    fn contains(&self, q: [f64; 3], tol: f64) -> bool {
        (0..3).all(|i| q[i] >= self.mn[i] - tol && q[i] <= self.mx[i] + tol)
    }
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|t| t.trim().parse().ok()))
}

/// A body's peg and lip boxes, read from their feature definitions.
fn peg_boxes(body: &str) -> Result<(Vec<Aabb>, Vec<Aabb>), PluginError> {
    let bf = run("model.body_features", json!({"body": body}))?;
    let (mut pegs, mut lips) = (Vec::new(), Vec::new());
    for f in bf["bodies"].as_array().into_iter().flatten().flat_map(|b| b["features"].as_array().into_iter().flatten()) {
        let name = f["name"].as_str().unwrap_or_default();
        let list = if PEG_NAMES.iter().any(|p| name.starts_with(p)) {
            &mut pegs
        } else if LIP_NAMES.iter().any(|p| name.starts_with(p)) {
            &mut lips
        } else {
            continue;
        };
        let def = run("timeline.inspect", json!({"feature": f["id"]}))?;
        let d = &def["definition"];
        if def["suppressed"].as_bool() == Some(true) || def["rolled_back"].as_bool() == Some(true) {
            continue;
        }
        let corner: Option<Vec<f64>> = d["corner"].as_array().map(|a| a.iter().filter_map(number).collect());
        let (Some(corner), Some(l), Some(w), Some(h)) = (corner, number(&d["length"]), number(&d["width"]), number(&d["height"])) else {
            continue;
        };
        if corner.len() != 3 {
            continue;
        }
        let mn = [corner[0], corner[1], corner[2]];
        list.push(Aabb { mn, mx: [mn[0] + l, mn[1] + w, mn[2] + h] });
    }
    Ok((pegs, lips))
}

/// Removes the clicked pegs: a cut box takes away everything that stands proud of the back face
/// where each peg is.
fn remove(p: &Value) -> Result<String, PluginError> {
    let picks = p["pegs"].as_array().filter(|a| !a.is_empty()).ok_or_else(|| invalid("pegs", "click the pegs to remove"))?;
    let mut by_body: Vec<(String, Vec<[f64; 3]>)> = Vec::new();
    for pk in picks {
        let body = pk["body"].as_str().ok_or_else(|| invalid("pegs", "click a face of a peg"))?;
        let q = vec3(&pk["point"]).ok_or_else(|| invalid("pegs", "the pick has no point"))?;
        match by_body.iter_mut().find(|(b, _)| b == body) {
            Some((_, v)) => v.push(q),
            None => by_body.push((body.to_string(), vec![q])),
        }
    }
    let mut removed = 0;
    for (body, points) in &by_body {
        let (pegs, lips) = peg_boxes(body)?;
        // Each peg with its lip: touching along one axis (`ax`), the same width on another, and
        // the same top on the last, whatever the rotation.
        let eq = |x: f64, y: f64| (x - y).abs() < 1e-6;
        let mut pairs: Vec<(Aabb, Aabb, usize, f64)> = Vec::new();
        for t in &pegs {
            for lv in &lips {
                for ax in 0..3 {
                    let dir = if eq(t.mx[ax], lv.mn[ax]) {
                        1.0
                    } else if eq(lv.mx[ax], t.mn[ax]) {
                        -1.0
                    } else {
                        continue;
                    };
                    let (o1, o2) = ((ax + 1) % 3, (ax + 2) % 3);
                    let same = |o: usize| eq(t.mn[o], lv.mn[o]) && eq(t.mx[o], lv.mx[o]);
                    let top = |o: usize| eq(t.mx[o], lv.mx[o]) || eq(t.mn[o], lv.mn[o]);
                    if (same(o1) && top(o2)) || (same(o2) && top(o1)) {
                        pairs.push((*t, *lv, ax, dir));
                    }
                }
            }
        }
        let mut done: Vec<usize> = Vec::new();
        let mut features = Vec::new();
        for q in points {
            let Some(k) = pairs.iter().position(|(t, lv, _, _)| t.contains(*q, 0.05) || lv.contains(*q, 0.05)) else {
                return Err(unsupported(&format!(
                    "the point ({:.1}, {:.1}, {:.1}) is not on a peg this plugin added",
                    q[0], q[1], q[2]
                )));
            };
            if done.contains(&k) {
                continue;
            }
            done.push(k);
            let (t, lv, ax, dir) = pairs[k];
            let m = 0.05;
            // Everything proud of the back face where the peg and its lip are; the back face is
            // EMBED from the arm's end on the part's side.
            let mut a = [0.0; 3];
            let mut b = [0.0; 3];
            for o in 0..3 {
                a[o] = t.mn[o].min(lv.mn[o]) - m;
                b[o] = t.mx[o].max(lv.mx[o]) + m;
            }
            if dir > 0.0 {
                a[ax] = t.mn[ax] + EMBED;
            } else {
                b[ax] = t.mx[ax] - EMBED;
            }
            removed += 1;
            features.push(make_box(body, a, b, "cut", &format!("Skådis peg removed {removed}"))?);
        }
        folder(features, "Skådis pegs removed")?;
    }
    Ok(json!({"removed": removed}).to_string())
}

/// An axis-aligned box between two opposite corners; returns the feature id.
fn make_box(body: &str, a: [f64; 3], b: [f64; 3], operation: &str, name: &str) -> Result<Value, PluginError> {
    let mn = [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])];
    let mx = [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])];
    let reply = run(
        "solid.box",
        json!({
            "length": mx[0] - mn[0], "width": mx[1] - mn[1], "height": mx[2] - mn[2],
            "corner": mn, "operation": operation, "targets": [body], "name": name
        }),
    )?;
    Ok(reply["feature"].clone())
}

fn run(command: &str, args: Value) -> Result<Value, PluginError> {
    let reply = commands::run(command, &args.to_string())?;
    serde_json::from_str(&reply).map_err(|e| invalid(command, e))
}

fn vec3(v: &Value) -> Option<[f64; 3]> {
    let a = v.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?])
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn invalid(field: &str, reason: impl ToString) -> PluginError {
    PluginError::InvalidInput(FieldFailure { field: field.into(), reason: reason.to_string() })
}

fn unsupported(reason: &str) -> PluginError {
    PluginError::Unsupported(reason.to_string())
}

export!(Plugin);
