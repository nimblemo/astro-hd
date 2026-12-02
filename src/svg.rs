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

    fn set(&mut self, id: impl Into<String>, value: &str) {
        self.set_raw(id, escape_xml(value));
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

fn escape_xml(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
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

const VARIABLE_KINDS: [(&str, [&str; 6]); 4] = [
    (
        "determination",
        ["appetite", "taste", "thirst", "touch", "sound", "light"],
    ),
    (
        "environment",
        [
            "caves",
            "markets",
            "kitchens",
            "mountains",
            "valleys",
            "shores",
        ],
    ),
    (
        "motivation",
        ["fear", "hope", "desire", "need", "guilt", "innocence"],
    ),
    (
        "perspective",
        [
            "survival",
            "possibility",
            "power",
            "wanting",
            "probability",
            "personal",
        ],
    ),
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

const SEPARATOR: &str = " \u{b7} ";
const CHANNELS_PER_LINE: usize = 3;
const CHANNEL_LINE_LENGTH: usize = 76;
const CHANNEL_LINE_HEIGHT: i32 = 28;
const CHANNELS_Y: i32 = 1448;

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

    renderer.set_raw("channel-on-color", "black");
    renderer.set_raw("channel-design-color", "#ff3b1b");
    renderer.set_raw("channel-third-color", "#2e9e4f");
    renderer.set_raw("svg-title", rust_i18n::t!("svg.title").to_string());
    renderer.set_raw("site-url", "https://github.com/nimblemo/astro-hd");
    renderer.set_raw("site-name", "github.com/nimblemo/astro-hd");
    set_labels(&mut renderer);

    draw_signs(&mut renderer);
    draw_planets(&mut renderer, chart);
    draw_gates(&mut renderer, &personality);
    draw_stripes(&mut renderer);
    light_bodygraph(&mut renderer, chart, &personality, &design);
    show_planet_rows(&mut renderer, chart);
    layout_footer(&mut renderer, chart);

    renderer.render_wheel()
}

fn set_labels(renderer: &mut Renderer) {
    const LABELS: [(&str, &str); 17] = [
        ("label-type", "svg.label.type"),
        ("label-strategy", "svg.label.strategy"),
        ("label-authority", "svg.label.authority"),
        ("label-profile", "svg.label.profile"),
        ("label-definition", "svg.label.definition"),
        ("label-not-self", "svg.label.not_self"),
        ("label-signature", "svg.label.signature"),
        ("label-aura", "svg.label.aura"),
        ("label-determination", "svg.label.determination"),
        ("label-environment", "svg.label.environment"),
        ("label-motivation", "svg.label.motivation"),
        ("label-perspective", "svg.label.perspective"),
        ("label-cross", "svg.label.cross"),
        ("label-channels", "svg.label.channels"),
        ("label-completed", "svg.label.completed"),
        ("label-transits", "svg.label.transits"),
        ("label-both", "svg.both"),
    ];
    for (id, key) in LABELS {
        renderer.set(id, &rust_i18n::t!(key));
    }
    renderer.set("gates-3-4-label", &rust_i18n::t!("svg.label.birth_gates"));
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
    for position in &chart.personality {
        let Some(planet) = PLANET_IDS.get(position.index) else {
            continue;
        };
        renderer.set_raw(
            "planet-explore",
            format!("activation.1.{} wheel.planets", planet.to_uppercase()),
        );
        renderer.set_num("longitude", wheel_angle(position.longitude));
        renderer.append_block("planets", "planet");
        renderer.append_block("planets", &format!("planet-{planet}"));
    }
}

fn draw_gates(renderer: &mut Renderer, personality: &HashSet<u8>) {
    let line_angle = 360.0 / (64.0 * 6.0);
    for (index, gate) in GATES_ORDER.iter().enumerate() {
        let degree = 360.0 * index as f64 / 64.0;
        renderer.set_num("degree-main", degree);
        renderer.set_num("degree-gate", degree + 360.0 / 128.0);

        let gate = *gate;
        let on_wheel = personality.contains(&gate);
        renderer.set_raw(
            "gate-class-iching",
            if on_wheel { "gate-on" } else { "gate-off" },
        );
        renderer.set_num("gate", gate);
        renderer.set_raw("gate-explore", "wheel.gates");
        if on_wheel {
            renderer.set_raw(
                "background-class",
                format!("gate-on-{}", GATE_COLOR[gate as usize]),
            );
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

fn footer_line(renderer: &mut Renderer, x: i32, y: i32, class: &str, text: &str) {
    renderer.set_num("line-x", x);
    renderer.set_num("line-y", y);
    renderer.set_raw("line-class", class);
    renderer.set_raw("line-text", escape_xml(text));
    renderer.append_block("footer-lines", "footer-line");
}

fn layout_footer(renderer: &mut Renderer, chart: &HdChart) {
    let mut y = 1110;
    footer_line(
        renderer,
        480,
        y,
        "title-footer",
        &rust_i18n::t!("svg.title"),
    );

    y += 28;
    renderer.set_num("legend-y", y);
    renderer.set_num("legend-swatch-y", y - 10);
    renderer.set("legend-first", &rust_i18n::t!("svg.personality"));
    renderer.set("legend-second", &rust_i18n::t!("svg.design"));
    renderer.set_raw("legend-first-side", "on");
    renderer.set_raw("legend-second-side", "design");
    renderer.set_raw("legend-both", "both");
    renderer.append_block("footer-lines", "footer-legend");

    let (local, utc) = local_and_utc(chart);
    let mut line = y + 40;
    footer_line(renderer, 480, line, "date", &local);
    line += 28;
    footer_line(renderer, 480, line, "date", &utc);
    line += 28;
    footer_line(
        renderer,
        480,
        line,
        "coordinates",
        &format!("UTC {:+}", chart.utc_offset),
    );

    let offset = line - 1200;
    renderer.set_num("analysis-offset", offset);

    renderer.set("analysis-type", &chart.hd_type);
    renderer.set("analysis-strategy", &chart.strategy);
    renderer.set("analysis-authority", &chart.authority);

    let (profile_personality, profile_design, profile_names) = profile_parts(chart);
    renderer.set_num("analysis-profile-personality", profile_personality);
    renderer.set_num("analysis-profile-design", profile_design);
    renderer.set("analysis-profile-names", &profile_names);

    renderer.set(
        "analysis-definition",
        chart
            .definition
            .as_ref()
            .map(|definition| definition.name.as_str())
            .unwrap_or(""),
    );
    renderer.set(
        "analysis-not-self",
        chart.type_not_self.as_deref().unwrap_or(""),
    );
    renderer.set(
        "analysis-signature",
        chart.type_signature.as_deref().unwrap_or(""),
    );
    renderer.set("analysis-aura", chart.type_aura.as_deref().unwrap_or(""));

    let personality_sun = chart.personality.first().map(|p| p.gate).unwrap_or(0);
    let personality_earth = chart.personality.get(1).map(|p| p.gate).unwrap_or(0);
    let design_sun = chart.design.first().map(|p| p.gate).unwrap_or(0);
    let design_earth = chart.design.get(1).map(|p| p.gate).unwrap_or(0);
    renderer.set("analysis-cross-name", cross_title(&chart.incarnation_cross));
    renderer.set(
        "analysis-cross-personality",
        &format!("{personality_sun}/{personality_earth}"),
    );
    renderer.set(
        "analysis-cross-design",
        &format!("{design_sun}/{design_earth}"),
    );

    renderer.set(
        "analysis-determination",
        &variable_arrow(0, chart.design.first().map(|p| (p.color, p.tone))),
    );
    renderer.set(
        "analysis-environment",
        &variable_arrow(1, chart.design.get(3).map(|p| (p.color, p.tone))),
    );
    renderer.set(
        "analysis-motivation",
        &variable_arrow(2, chart.personality.first().map(|p| (p.color, p.tone))),
    );
    renderer.set(
        "analysis-perspective",
        &variable_arrow(3, chart.personality.get(3).map(|p| (p.color, p.tone))),
    );

    let channels = channel_items(chart);
    let lines = group_lines(&channels);
    for (index, items) in lines.iter().enumerate() {
        let channel_y = CHANNELS_Y + CHANNEL_LINE_HEIGHT * index as i32;
        renderer.set_num("channel-line-y", channel_y);
        renderer.set_num("channel-line-hit-y", channel_y - 20);
        renderer.set_raw("line-items", "");
        for (item_index, item) in items.iter().enumerate() {
            renderer.set_raw("line-item-text", escape_xml(item));
            renderer.set_raw(
                "line-item-separator",
                if item_index + 1 < items.len() {
                    SEPARATOR
                } else {
                    ""
                },
            );
            renderer.append_block("line-items", "line-item");
        }
        renderer.append_block("analysis-channels", "analysis-channel-line");
    }

    let last = CHANNELS_Y + CHANNEL_LINE_HEIGHT * (lines.len() as i32 - 1);
    renderer.set_block("analysis", "analysis-lines");

    let bottom = last + offset;
    renderer.set_num("site-y", bottom + 46);
    renderer.set_num("height", bottom + 46 + 14);
}

/// The name of the cross without the gates, which the template prints itself.
fn cross_title(cross: &str) -> &str {
    match cross.rfind(" (") {
        Some(index) => &cross[..index],
        None => cross,
    }
}

fn variable_arrow(kind: usize, value: Option<(u8, u8)>) -> String {
    let Some((color, tone)) = value else {
        return String::new();
    };
    let Some((kind_key, names)) = VARIABLE_KINDS.get(kind) else {
        return String::new();
    };
    let Some(name_key) = names.get(color.saturating_sub(1) as usize) else {
        return String::new();
    };
    let name_key = format!("svg.variable.{kind_key}.{name_key}");
    let name = rust_i18n::t!(&name_key).to_string();
    if tone <= 3 {
        format!("\u{2190} {name}")
    } else {
        format!("{name} \u{2192}")
    }
}

fn profile_parts(chart: &HdChart) -> (u8, u8, String) {
    let mut personality = None;
    let mut design = None;
    if let Some(lines) = &chart.profile_lines {
        for line in lines {
            if line.side == "personality" {
                personality = Some(line.line);
            } else if line.side == "design" {
                design = Some(line.line);
            }
        }
    }
    if personality.is_none() || design.is_none() {
        let mut parts = chart.profile.split('/');
        let first = parts.next().and_then(|p| p.trim().parse::<u8>().ok());
        let second = parts.next().and_then(|p| p.trim().parse::<u8>().ok());
        personality = personality.or(first);
        design = design.or(second);
    }

    let names = chart
        .profile_lines
        .as_ref()
        .map(|lines| {
            let mut personality_name = None;
            let mut design_name = None;
            for line in lines {
                if line.side == "personality" {
                    personality_name = Some(line.name.clone());
                } else if line.side == "design" {
                    design_name = Some(line.name.clone());
                }
            }
            format!(
                "{} / {}",
                personality_name.unwrap_or_default(),
                design_name.unwrap_or_default()
            )
        })
        .unwrap_or_default();

    (personality.unwrap_or(0), design.unwrap_or(0), names)
}

fn channel_items(chart: &HdChart) -> Vec<String> {
    let mut channels: Vec<(u8, u8, String)> = chart
        .channels
        .iter()
        .map(|channel| {
            let (first, second) = channel
                .key
                .split_once('-')
                .and_then(|(a, b)| Some((a.parse::<u8>().ok()?, b.parse::<u8>().ok()?)))
                .unwrap_or((0, 0));
            (
                first.min(second),
                first.max(second),
                format!("{} {}", channel.key, channel.name),
            )
        })
        .collect();
    channels.sort_by_key(|(first, second, _)| (*first, *second));
    channels.into_iter().map(|(_, _, text)| text).collect()
}

fn group_lines(items: &[String]) -> Vec<Vec<String>> {
    let mut lines = Vec::new();
    let mut line: Vec<String> = Vec::new();
    let mut length = 0usize;
    for item in items {
        if !line.is_empty()
            && (line.len() == CHANNELS_PER_LINE
                || length + SEPARATOR.len() + item.len() > CHANNEL_LINE_LENGTH)
        {
            lines.push(std::mem::take(&mut line));
            length = 0;
        }
        length += (if line.is_empty() { 0 } else { SEPARATOR.len() }) + item.len();
        line.push(item.clone());
    }
    if !line.is_empty() {
        lines.push(line);
    }
    if lines.is_empty() {
        lines.push(vec![rust_i18n::t!("svg.none").to_string()]);
    }
    lines
}

fn local_and_utc(chart: &HdChart) -> (String, String) {
    use chrono::{Duration, NaiveDate, NaiveTime};

    let date = NaiveDate::parse_from_str(&chart.birth_date, "%Y-%m-%d");
    let time = NaiveTime::parse_from_str(&chart.birth_time, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(&chart.birth_time, "%H:%M:%S"));

    match (date, time) {
        (Ok(date), Ok(time)) => {
            let seconds = (chart.utc_offset * 3600.0).round() as i64;
            let utc = date.and_time(time) - Duration::seconds(seconds);
            (
                format_moment(date, time),
                format!("{} UTC", format_moment(utc.date(), utc.time())),
            )
        }
        _ => (
            format!("{} {}", chart.birth_date, chart.birth_time),
            String::new(),
        ),
    }
}

fn format_moment(date: chrono::NaiveDate, time: chrono::NaiveTime) -> String {
    use chrono::{Datelike, Timelike};

    const WEEKDAY_KEYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
    const MONTH_KEYS: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];

    let weekday_key = format!(
        "svg.weekday.{}",
        WEEKDAY_KEYS[date.weekday().num_days_from_sunday() as usize]
    );
    let month_key = format!("svg.month.{}", MONTH_KEYS[date.month0() as usize]);
    let weekday = rust_i18n::t!(&weekday_key).to_string();
    let month = rust_i18n::t!(&month_key).to_string();

    let hour = time.hour();
    let hour12 = match hour % 12 {
        0 => 12,
        value => value,
    };
    let ampm = if hour < 12 {
        rust_i18n::t!("svg.am").to_string()
    } else {
        rust_i18n::t!("svg.pm").to_string()
    };

    rust_i18n::t!(
        "svg.date",
        weekday = weekday,
        month = month,
        day = date.day().to_string(),
        year = date.year().to_string(),
        hour = format!("{hour:02}"),
        h12 = hour12.to_string(),
        minute = format!("{:02}", time.minute()),
        ampm = ampm
    )
    .to_string()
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
        assert!(svg.contains("Human Design Birth Chart"));
        assert!(svg.contains("12-22 Openness"));
        assert!(!svg.contains("{{v "));
        assert!(!svg.contains("<!--v "));
        assert!(!svg.contains("<!--b "));
        assert!(!svg.contains("<!--i "));
    }
}
