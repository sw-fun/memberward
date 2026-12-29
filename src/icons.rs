//! Small pictures of towers, pests and markers for the README, made from the
//! same shapes and colours as the game. After changing those, run:
//!   UPDATE_ICONS=1 cargo test icons

use crate::creep::DEFS;
use crate::crescendo;
use crate::grid::ALL_BOOSTS;
use crate::tower::{Family, ALL_FAMILIES, SHADES};

/// The board's dark ground, so light and dark shapes both show on any page.
const GROUND: &str = "#2a221c";

fn svg(w: usize, h: usize, label: &str, body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" role=\"img\" aria-label=\"{label}\">{body}</svg>\n")
}

fn ground(w: usize, h: usize) -> String {
    format!("<rect width=\"{w}\" height=\"{h}\" rx=\"5\" fill=\"{GROUND}\"/>")
}

/// A new tower and its four Power tiers, as `render::draw_tower` draws them.
fn tower(f: Family) -> String {
    const CELL: f32 = 34.0;
    let (w, h) = (CELL as usize * SHADES, CELL as usize);
    let mut body = ground(w, h);
    for (i, (_, color)) in f.shades().iter().enumerate() {
        let size = CELL * (0.62 + 0.06 * i as f32);
        let at = |size: f32| {
            format!("translate({:.2} {:.2}) scale({:.3})", (i as f32 + 0.5) * CELL - size / 2.0, (CELL - size) / 2.0, size / 24.0)
        };
        let (shape, edge) = (f.shape(), f.edge());
        let rim = if i >= 2 { "#ffffff" } else { edge };
        body += &format!(
            "<g transform=\"{}\"><path d=\"{shape}\" fill=\"{color}\"/><path d=\"{}\" fill=\"none\" stroke=\"{edge}\" stroke-width=\"1.3\"/><path d=\"{shape}\" fill=\"none\" stroke=\"{rim}\" stroke-width=\"1.5\"/></g>",
            at(size), f.texture());
        if i >= 3 {
            let glow = if i >= 4 { 1.0 } else { 0.6 };
            body += &format!("<path transform=\"{}\" d=\"{shape}\" fill=\"#fff\" fill-opacity=\"{glow}\"/>", at(size * 0.42));
        }
    }
    svg(w, h, &format!("{} tower, new to fully upgraded", f.name()), &body)
}

fn all() -> Vec<(String, String)> {
    let file = |kind: &str, name: &str| format!("{kind}-{}.svg", name.to_lowercase().replace(' ', "-"));
    let mut icons: Vec<_> = ALL_FAMILIES.into_iter().map(|f| (file("tower", f.name()), tower(f))).collect();
    for d in &DEFS {
        let (k, f) = (d.kind, d.kind.family());
        let (color, edge) = (k.color(), f.edge());
        let line = if f == Family::Black { edge } else { color };
        let body = format!(
            "{}<g transform=\"translate(5.6 5.6) scale(0.6)\"><path d=\"{}\" fill=\"none\" stroke=\"{line}\" stroke-width=\"3\"/><path d=\"{}\" fill=\"{color}\" stroke=\"{edge}\" stroke-width=\"1.5\"/><circle cx=\"24\" cy=\"24\" r=\"14\" fill=\"{color}\" stroke=\"{edge}\" stroke-width=\"1.5\"/><path transform=\"translate(14.4 14.4) scale(0.8)\" d=\"{}\" fill=\"{edge}\" fill-opacity=\"0.75\"/></g>",
            ground(40, 40), k.legs(), k.wings(), f.shape());
        icons.push((file("pest", k.name()), svg(40, 40, k.name(), &body)));
    }
    icons.push(("crescendo.svg".into(), svg(40, 40, "Crescendo", &format!(
        "{}<g transform=\"translate(5.6 5.6) scale(1.2)\"><path d=\"{}\" fill=\"#ffd54f\"/><path d=\"{}\" fill=\"none\" stroke=\"#ffffff\"/></g>",
        ground(40, 40), crescendo::FRAME, crescendo::STRINGS))));
    for b in ALL_BOOSTS {
        let mark = match b.family() {
            Some(f) => format!("<path transform=\"translate(3 3) scale(0.583)\" d=\"{}\" fill=\"none\" stroke=\"#14100e\" stroke-width=\"3.4\"/>", f.shape()),
            None => format!("<text x=\"10\" y=\"15\" text-anchor=\"middle\" font-family=\"sans-serif\" font-weight=\"bold\" font-size=\"14\" fill=\"#14100e\">{}</text>", b.letter()),
        };
        let body = format!("<rect width=\"20\" height=\"20\" rx=\"2\" fill=\"{}\"/>{mark}", b.color());
        icons.push((file("marker", b.letter()), svg(20, 20, b.name(), &body)));
    }
    icons
}

#[test]
fn icons_match_the_game() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("images/icons");
    let update = std::env::var_os("UPDATE_ICONS").is_some();
    if update {
        std::fs::create_dir_all(&dir).unwrap();
    }
    for (name, svg) in all() {
        let path = dir.join(&name);
        if update {
            std::fs::write(&path, &svg).unwrap();
        }
        let have = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(have == svg, "images/icons/{name} is out of date: UPDATE_ICONS=1 cargo test icons");
    }
}
