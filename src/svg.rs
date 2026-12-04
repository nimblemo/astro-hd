//! SVG chart drawing.
//!
//! The drawing is filled into static SVG templates taken from Gates of Humanity
//! (https://github.com/nimblemo/GatesOfHumanity, Apache-2.0): the geometry of the
//! wheel and of the body graph is authored once in `assets/svg`, and only the
//! values and the CSS classes are provided at runtime.
//!
//! The templates use the RIFE2 template syntax (`{{v id/}}`, `<!--b name-->`,
//! `<!--bv name-->`, `<!--i name/-->`), which the small engine below implements.

use crate::models::HdChart;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

type Nodes = Arc<Vec<Node>>;

enum Node {
    Text(String),
    Value { id: String, default: Option<Nodes> },
    BlockValue { name: String, body: Nodes },
    BlockDef,
    Include(&'static str),
}

struct Templates {
    wheel: Nodes,
    blocks: HashMap<String, Nodes>,
    includes: HashMap<&'static str, Nodes>,
}

static TEMPLATES: OnceLock<Templates> = OnceLock::new();

fn templates() -> &'static Templates {
    TEMPLATES.get_or_init(|| {
        let mut blocks = HashMap::new();
        let bodygraph = parse_template(include_str!("../assets/svg/bodygraph.svg"), &mut blocks);
        let planet_paths =
            parse_template(include_str!("../assets/svg/planet_paths.svg"), &mut blocks);
        let wheel = parse_template(include_str!("../assets/svg/wheel.svg"), &mut blocks);

        let mut includes = HashMap::new();
        includes.insert("bodygraph", bodygraph);
        includes.insert("planet_paths", planet_paths);

        Templates {
            wheel,
            blocks,
            includes,
        }
    })
}

// ---------------------------------------------------------------------------
// RIFE2 template subset
// ---------------------------------------------------------------------------

fn parse_template(src: &str, blocks: &mut HashMap<String, Nodes>) -> Nodes {
    let mut pos = 0;
    Arc::new(parse_until(src, &mut pos, None, blocks))
}

fn parse_until(
    src: &str,
    pos: &mut usize,
    until: Option<&str>,
    blocks: &mut HashMap<String, Nodes>,
) -> Vec<Node> {
    let mut nodes = Vec::new();
    let mut cursor = *pos;

    loop {
        let next_curly = src[cursor..].find("{{").map(|i| cursor + i);
        let next_comment = src[cursor..].find("<!--").map(|i| cursor + i);
        let next = match (next_curly, next_comment) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };

        let Some(idx) = next else {
            nodes.push(Node::Text(src[cursor..].to_string()));
            *pos = src.len();
            return nodes;
        };

        // The closing marker of the enclosing tag ends this run of nodes.
        if let Some(marker) = until {
            if src[idx..].starts_with(marker) {
                if idx > cursor {
                    nodes.push(Node::Text(src[cursor..idx].to_string()));
                }
                *pos = idx + marker.len();
                return nodes;
            }
        }

        if idx > cursor {
            nodes.push(Node::Text(src[cursor..idx].to_string()));
        }

        if src[idx..].starts_with("{{") {
            let Some(end_rel) = src[idx + 2..].find("}}") else {
                nodes.push(Node::Text(src[idx..].to_string()));
                *pos = src.len();
                return nodes;
            };
            let end = idx + 2 + end_rel;
            let inner = src[idx + 2..end].trim();
            let after = end + 2;

            if let Some(id) = inner.strip_prefix("v ").and_then(|r| r.strip_suffix('/')) {
                nodes.push(Node::Value {
                    id: id.trim().to_string(),
                    default: None,
                });
                cursor = after;
            } else if let Some(id) = inner.strip_prefix("v ") {
                *pos = after;
                let body = parse_until(src, pos, Some("{{/v}}"), blocks);
                nodes.push(Node::Value {
                    id: id.trim().to_string(),
                    default: Some(Arc::new(body)),
                });
                cursor = *pos;
            } else {
                nodes.push(Node::Text(src[idx..after].to_string()));
                cursor = after;
            }
        } else {
            let Some(end_rel) = src[idx + 4..].find("-->") else {
                nodes.push(Node::Text(src[idx..].to_string()));
                *pos = src.len();
                return nodes;
            };
            let end = idx + 4 + end_rel;
            let inner = src[idx + 4..end].trim();
            let after = end + 3;

            if let Some(id) = inner.strip_prefix("v ").and_then(|r| r.strip_suffix('/')) {
                nodes.push(Node::Value {
                    id: id.trim().to_string(),
                    default: None,
                });
                cursor = after;
            } else if let Some(id) = inner.strip_prefix("v ") {
                *pos = after;
                let body = parse_until(src, pos, Some("<!--/v-->"), blocks);
                nodes.push(Node::Value {
                    id: id.trim().to_string(),
                    default: Some(Arc::new(body)),
                });
                cursor = *pos;
            } else if let Some(name) = inner.strip_prefix("bv ") {
                *pos = after;
                let body = Arc::new(parse_until(src, pos, Some("<!--/bv-->"), blocks));
                blocks.insert(name.trim().to_string(), body.clone());
                nodes.push(Node::BlockValue {
                    name: name.trim().to_string(),
                    body,
                });
                cursor = *pos;
            } else if let Some(name) = inner.strip_prefix("b ") {
                *pos = after;
                let body = Arc::new(parse_until(src, pos, Some("<!--/b-->"), blocks));
                blocks.insert(name.trim().to_string(), body);
                nodes.push(Node::BlockDef);
                cursor = *pos;
            } else if let Some(name) = inner.strip_prefix("i ").and_then(|r| r.strip_suffix('/')) {
                match name.trim() {
                    "bodygraph" => nodes.push(Node::Include("bodygraph")),
                    "planet_paths" => nodes.push(Node::Include("planet_paths")),
                    other => nodes.push(Node::Text(format!("<!--i {other}/-->"))),
                }
                cursor = after;
            } else {
                nodes.push(Node::Text(src[idx..after].to_string()));
                cursor = after;
            }
        }
    }
}

struct Renderer<'a> {
    templates: &'a Templates,
    values: HashMap<String, String>,
}

impl<'a> Renderer<'a> {
    fn new(templates: &'a Templates) -> Self {
        Self {
            templates,
            values: HashMap::new(),
        }
    }

    fn set_raw(&mut self, id: impl Into<String>, value: impl Into<String>) {
        self.values.insert(id.into(), value.into());
    }

    fn set_num(&mut self, id: impl Into<String>, value: impl std::fmt::Display) {
        self.set_raw(id, value.to_string());
    }

    fn render(&mut self, nodes: &Nodes, out: &mut String) {
        for node in nodes.iter() {
            match node {
                Node::Text(text) => out.push_str(text),
                Node::Value { id, default } => {
                    if let Some(value) = self.values.get(id) {
                        out.push_str(value);
                    } else if let Some(default) = default {
                        self.render(default, out);
                    }
                }
                Node::BlockValue { name, body } => {
                    if let Some(value) = self.values.get(name) {
                        out.push_str(value);
                    } else {
                        self.render(body, out);
                    }
                }
                Node::BlockDef => {}
                Node::Include(name) => {
                    if let Some(included) = self.templates.includes.get(name).cloned() {
                        self.render(&included, out);
                    }
                }
            }
        }
    }

    fn render_block(&mut self, name: &str) -> Option<String> {
        let body = self.templates.blocks.get(name)?.clone();
        let mut out = String::new();
        self.render(&body, &mut out);
        Some(out)
    }

    fn set_block(&mut self, target: &str, name: &str) {
        let rendered = self.render_block(name).unwrap_or_default();
        self.set_raw(target, rendered);
    }

    fn append_block(&mut self, target: &str, name: &str) {
        let rendered = self.render_block(name);
        let entry = self.values.entry(target.to_string()).or_default();
        if let Some(rendered) = rendered {
            entry.push_str(&rendered);
        }
    }

    fn render_wheel(&mut self) -> String {
        let wheel = self.templates.wheel.clone();
        let mut out = String::new();
        self.render(&wheel, &mut out);
        out
    }
}

// ---------------------------------------------------------------------------
// Chart data used by the templates
// ---------------------------------------------------------------------------

const SIGNS: [&str; 12] = [
    "sagittarius",
    "scorpio",
    "libra",
    "virgo",
    "leo",
    "cancer",
    "gemini",
    "taurus",
    "aries",
    "pisces",
    "aquarius",
    "capricorn",
];

const PLANET_IDS: [&str; 13] = [
    "sun",
    "earth",
    "moon",
    "north_node",
    "south_node",
    "mercury",
    "venus",
    "mars",
    "jupiter",
    "saturn",
    "uranus",
    "neptune",
    "pluto",
];

const GATES_ORDER: [u8; 64] = [
    11, 26, 5, 9, 34, 14, 43, 1, 44, 28, 50, 32, 57, 48, 18, 46, 6, 47, 64, 40, 59, 29, 4, 7, 33,
    31, 56, 62, 53, 39, 52, 15, 12, 45, 35, 16, 20, 8, 23, 2, 24, 27, 3, 42, 51, 21, 17, 25, 36,
    22, 63, 37, 55, 30, 49, 13, 19, 41, 60, 61, 54, 38, 58, 10,
];

const STRIPE_ANGLES: [(&str, i32); 15] = [
    ("vert", 0),
    ("16-48", 34),
    ("20-57", 30),
    ("10", 90),
    ("34", 120),
    ("35-36", -34),
    ("12-22", -30),
    ("45-21", -23),
    ("25-51", -36),
    ("40-37", -50),
    ("26-44", 78),
    ("50-27", 104),
    ("6-59", -104),
    ("bottom-left", 126),
    ("bottom-right", -126),
];

const GATE_COLOR: [&str; 65] = [
    "", "yellow", "yellow", "red", "green", "red", "brown", "yellow", "brown", "red", "yellow",
    "green", "brown", "yellow", "red", "yellow", "brown", "green", "brown", "brown", "brown",
    "red", "brown", "brown", "green", "yellow", "red", "red", "brown", "red", "brown", "brown",
    "brown", "brown", "red", "brown", "brown", "brown", "brown", "brown", "red", "brown", "red",
    "green", "brown", "brown", "yellow", "green", "brown", "brown", "brown", "red", "brown",
    "brown", "brown", "brown", "brown", "brown", "brown", "red", "brown", "yellow", "brown",
    "yellow", "yellow",
];

// The six lines of every hexagram, line 1 in the lowest bit.
const GATE_ICHING: [u8; 65] = [
    0, 0b111111, 0b000000, 0b010001, 0b100010, 0b010111, 0b111010, 0b000010, 0b010000, 0b110111,
    0b111011, 0b000111, 0b111000, 0b111101, 0b101111, 0b000100, 0b001000, 0b011001, 0b100110,
    0b000011, 0b110000, 0b101001, 0b100101, 0b100000, 0b000001, 0b111001, 0b100111, 0b100001,
    0b011110, 0b010010, 0b101101, 0b011100, 0b001110, 0b111100, 0b001111, 0b101000, 0b000101,
    0b110101, 0b101011, 0b010100, 0b001010, 0b100011, 0b110001, 0b011111, 0b111110, 0b011000,
    0b000110, 0b011010, 0b010110, 0b011101, 0b101110, 0b001001, 0b100100, 0b110100, 0b001011,
    0b001101, 0b101100, 0b110110, 0b011011, 0b110010, 0b010011, 0b110011, 0b001100, 0b010101,
    0b101010,
];

fn normalize_degrees(degrees: f64) -> f64 {
    let mut value = degrees % 360.0;
    if value < 0.0 {
        value += 360.0;
    }
    value
}

/// The angle on the wheel drawing for an ecliptic longitude.
///
/// The drawing runs the other way from the longitude and has the start of gate
/// 41, at 302 degrees, at 58 gates of 5.625 degrees.
fn wheel_angle(longitude: f64) -> f64 {
    normalize_degrees(-91.75 - longitude)
}

fn center_class(key: &str, defined: bool) -> &'static str {
    if !defined {
        return "center-off";
    }
    match key {
        "head" | "g" => "gate-on-yellow",
        "ajna" => "gate-on-green",
        "heart" | "sacral" => "gate-on-red",
        "throat" | "splenic" | "solar_plexus" | "root" => "gate-on-brown",
        _ => "center-off",
    }
}

fn center_id(key: &str) -> &str {
    match key {
        "solar_plexus" => "solar",
        "splenic" => "spleen",
        other => other,
    }
}

fn sides_style(
    personality: &HashSet<u8>,
    design: &HashSet<u8>,
    gates: &[u8],
) -> Option<&'static str> {
    let in_personality = gates.iter().any(|gate| personality.contains(gate));
    let in_design = gates.iter().any(|gate| design.contains(gate));
    match (in_personality, in_design) {
        (true, true) => Some("both"),
        (true, false) => Some("on"),
        (false, true) => Some("design"),
        (false, false) => None,
    }
}

// ---------------------------------------------------------------------------
// Drawing
// ---------------------------------------------------------------------------

/// Draws a birth chart: the wheel with its gates and planets, the body graph,
/// the rows of planets and the properties below them.
pub fn render_chart(chart: &HdChart) -> String {
    let templates = templates();
    let mut renderer = Renderer::new(templates);

    let personality: HashSet<u8> = chart
        .personality
        .iter()
        .map(|position| position.gate)
        .collect();
    let design: HashSet<u8> = chart.design.iter().map(|position| position.gate).collect();

    renderer.set_raw("channel-on-color", "#1f1e1a");
    renderer.set_raw("channel-design-color", "#cda079");
    renderer.set_raw("channel-third-color", "#8c887e");
    renderer.set_raw("svg-title", rust_i18n::t!("svg.title").to_string());

    draw_signs(&mut renderer);
    draw_planets(&mut renderer, chart);
    draw_gates(&mut renderer, &personality, &design);
    draw_stripes(&mut renderer);
    light_bodygraph(&mut renderer, chart, &personality, &design);
    show_planet_rows(&mut renderer, chart);
    renderer.set_num("height", 1300);

    renderer.render_wheel()
}

fn draw_signs(renderer: &mut Renderer) {
    let mut degree = 13.25;
    for sign in SIGNS {
        renderer.set_num("degree", degree);
        renderer.append_block("signs", &format!("sign-{sign}"));
        for tick in 1..=6 {
            renderer.set_num(format!("degree{tick}"), degree + 5.0 * (tick as f64 - 4.0));
        }
        renderer.append_block("astro-lines", "astro-line");
        degree += 30.0;
    }
}

fn draw_planets(renderer: &mut Renderer, chart: &HdChart) {
    for (row, positions) in [&chart.personality, &chart.design].iter().enumerate() {
        let side = if row == 0 { "personality" } else { "design" };
        for position in positions.iter() {
            let Some(planet) = PLANET_IDS.get(position.index) else {
                continue;
            };
            renderer.set_raw(
                "planet-explore",
                format!(
                    "activation.{}.{} wheel.planets",
                    row + 1,
                    planet.to_uppercase()
                ),
            );
            renderer.set_num("longitude", wheel_angle(position.longitude));
            renderer.set_raw("planet-side", side);
            renderer.set_raw("planet-glyph", *planet);
            renderer.append_block("planets", "planet-marker");
        }
    }
}

fn draw_gates(renderer: &mut Renderer, personality: &HashSet<u8>, design: &HashSet<u8>) {
    let line_angle = 360.0 / (64.0 * 6.0);
    for (index, gate) in GATES_ORDER.iter().enumerate() {
        let degree = 360.0 * index as f64 / 64.0;
        renderer.set_num("degree-main", degree);
        renderer.set_num("degree-gate", degree + 360.0 / 128.0);

        let gate = *gate;
        let in_personality = personality.contains(&gate);
        let in_design = design.contains(&gate);
        let gate_class = if in_personality {
            "gate-on"
        } else if in_design {
            "gate-design"
        } else {
            "gate-off"
        };
        renderer.set_raw("gate-class-iching", gate_class);
        renderer.set_num("gate", gate);
        renderer.set_raw("gate-explore", "wheel.gates");
        if in_personality || in_design {
            renderer.set_raw(
                "background-class",
                format!("gate-on-{}", GATE_COLOR[gate as usize]),
            );
            renderer.set_num("gate-opacity", if in_personality { 0.3 } else { 0.16 });
            renderer.append_block("gate-backgrounds", "gate-background");
        }

        renderer.set_raw("class", format!("iching{}", index % 2));
        for line in 1..=6usize {
            renderer.set_num(
                format!("degree{line}"),
                degree + line_angle / 2.0 + (6 - line) as f64 * line_angle,
            );
            let yang = GATE_ICHING[gate as usize] & (1 << (line - 1)) != 0;
            renderer.set_block(
                &format!("iching{line}"),
                &format!("iching{line}-{}", if yang { "on" } else { "off" }),
            );
        }

        renderer.append_block("hd-segments", "hd-segment");
        renderer.append_block("gate-hits", "gate-hit");
    }
}

fn draw_stripes(renderer: &mut Renderer) {
    renderer.set_raw("combo", "both");
    renderer.set_num("stripes-height", 3 * 2);
    renderer.set_raw("stripes", "");
    for (index, side) in ["on", "design"].iter().enumerate() {
        renderer.set_num("stripe-y", 3 * index);
        renderer.set_raw("side", *side);
        renderer.append_block("stripes", "stripe");
    }
    for (id, angle) in STRIPE_ANGLES {
        renderer.set_raw("angle-id", id);
        renderer.set_num("angle", angle);
        renderer.append_block("stripe-patterns", "stripe-pattern");
        renderer.append_block("stripe-styles", "stripe-style");
        if id == "20-57" {
            renderer.append_block("stripe-styles", "stripe-stroke-style");
        }
    }
}

fn light_bodygraph(
    renderer: &mut Renderer,
    chart: &HdChart,
    personality: &HashSet<u8>,
    design: &HashSet<u8>,
) {
    for gate in 1..=64u8 {
        let style = sides_style(personality, design, &[gate]).unwrap_or("off");
        renderer.set_raw(format!("hd-channel-{gate}"), format!("hd-channel-{style}"));
    }

    let integration = if (personality.contains(&10)
        || personality.contains(&20)
        || design.contains(&10)
        || design.contains(&20))
        && (personality.contains(&34)
            || personality.contains(&57)
            || design.contains(&34)
            || design.contains(&57))
    {
        let style = sides_style(personality, design, &[10, 20, 34, 57]).unwrap_or("off");
        format!("hd-channel-{style}-stroke")
    } else {
        "hd-channel-off-stroke".to_string()
    };
    renderer.set_raw("hd-channel-20-57", integration);

    for center in &chart.centers {
        renderer.set_raw(
            format!("hd-center-{}", center_id(&center.key)),
            center_class(&center.key, center.defined),
        );
    }

    let mut all: HashSet<u8> = personality.clone();
    all.extend(design);
    for gate in 1..=64u8 {
        renderer.set_raw(
            format!("gate-class-{gate}"),
            if all.contains(&gate) {
                "small-on"
            } else {
                "small-off"
            },
        );
    }
}

fn show_planet_rows(renderer: &mut Renderer, chart: &HdChart) {
    for (row, positions) in [&chart.personality, &chart.design].iter().enumerate() {
        for position in positions.iter() {
            let Some(planet) = PLANET_IDS.get(position.index) else {
                continue;
            };
            renderer.set_num(
                format!("{planet}-gate{}", row + 1),
                format!("{}.{}", position.gate, position.line),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::render_chart;
    use crate::calc;
    use crate::scenario::ContentNeeds;

    #[test]
    fn draws_a_birth_chart() {
        let chart = calc::build_chart(1986, 5, 19, 12, 0, 6.0, ContentNeeds::for_svg(), "en");
        let svg = render_chart(&chart);

        assert!(svg.starts_with("<svg"));
        assert!(svg.trim_end().ends_with("</svg>"));
        assert_eq!(svg.matches("<svg").count(), 1);
        assert!(svg.contains("activation.1.SUN"));
        assert!(svg.contains("activation.2.SUN"));
        assert!(!svg.contains("Incarnation Cross"));
        assert!(!svg.contains("12-22 Openness"));
        assert!(!svg.contains("{{v "));
        assert!(!svg.contains("<!--v "));
        assert!(!svg.contains("<!--b "));
        assert!(!svg.contains("<!--i "));
    }
}
