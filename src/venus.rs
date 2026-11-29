//! Venus Sequence (Golden Path steps 11–23).
//!
//! Six spheres are read from positions that the chart already calculates;
//! passages between them are universal constants. All explanatory texts live in
//! `data/venus_sequence_{ru,en,es}.json`.

use crate::astro_calc::HdPlanet;
use crate::data::database::{self, HdDatabase};
use crate::data::gates::GatePosition;
use crate::models::*;

/// Spheres in reading order with the planet and column they are taken from.
const SPHERES: [(&str, HdPlanet, &str); 6] = [
    ("purpose", HdPlanet::Earth, "personality"),
    ("attraction", HdPlanet::Moon, "design"),
    ("iq", HdPlanet::Venus, "personality"),
    ("eq", HdPlanet::Mars, "personality"),
    ("sq", HdPlanet::Venus, "design"),
    ("core", HdPlanet::Mars, "design"),
];

/// Step number → sphere id. The remaining steps (11, 12, 15, 17, 19, 21, 23)
/// are constant passages.
const STEP_SPHERES: [(u8, &str); 6] = [
    (13, "purpose"),
    (14, "attraction"),
    (16, "iq"),
    (18, "eq"),
    (20, "sq"),
    (22, "core"),
];

/// Build the Venus Sequence map from the already calculated positions.
pub fn build_venus_sequence(
    pers_gates: &[(HdPlanet, GatePosition)],
    des_gates: &[(HdPlanet, GatePosition)],
    db: &HdDatabase,
    lang: &str,
    with_descriptions: bool,
) -> Option<VenusSequence> {
    let data = database::get_venus_sequence(lang);
    let mut spheres = Vec::with_capacity(SPHERES.len());

    for (key, planet, side) in SPHERES {
        let positions = if side == "personality" {
            pers_gates
        } else {
            des_gates
        };
        let gp = positions
            .iter()
            .find(|(p, _)| *p == planet)
            .map(|(_, gp)| gp)?;
        let sphere_data = data.spheres.get(key)?;
        let line_data = sphere_data.lines.get(&gp.line.to_string());
        let gate_data = db.gates.get(&gp.gate.to_string());
        let gene_key = gate_data.and_then(|g| g.gene_key.as_ref());

        spheres.push(VenusSphere {
            key: key.to_string(),
            name: sphere_data.name.clone(),
            planet: planet.name(),
            planet_symbol: planet.symbol(),
            side: side.to_string(),
            gate: gp.gate,
            line: gp.line,
            key_line: format!("{}.{}", gp.gate, gp.line),
            gate_name: gate_data.map(|g| g.name.clone()),
            shadow: gene_key
                .and_then(|gk| gk.shadow.as_ref())
                .and_then(|shadow| shadow.name.clone()),
            gift: gene_key
                .and_then(|gk| gk.gift.as_ref())
                .and_then(|gift| gift.name.clone()),
            siddhi: gene_key
                .and_then(|gk| gk.siddhi.as_ref())
                .and_then(|siddhi| siddhi.name.clone()),
            line_name: line_data.map(|line| line.name.clone()).unwrap_or_default(),
            line_shadow: line_data.and_then(|line| line.shadow.clone()),
            line_gift: line_data.and_then(|line| line.gift.clone()),
            line_description: if with_descriptions {
                line_data
                    .map(|line| line.description.clone())
                    .unwrap_or_default()
            } else {
                String::new()
            },
            question: sphere_data.question.clone(),
            moment: sphere_data.moment.clone(),
            description: if with_descriptions {
                sphere_data.description.clone()
            } else {
                String::new()
            },
        });
    }

    let mut steps = Vec::with_capacity(13);
    for n in 11..=23u8 {
        if let Some((_, sphere_key)) = STEP_SPHERES.iter().find(|(step, _)| *step == n) {
            let sphere = spheres.iter().find(|s| s.key == *sphere_key)?;
            let sphere_data = data.spheres.get(*sphere_key)?;
            steps.push(VenusStep {
                n,
                kind: "sphere".to_string(),
                title: sphere_data.step_title.clone(),
                gates: vec![sphere.gate],
                sphere: Some(sphere.key.clone()),
                keys: vec![build_key(sphere.gate, db)],
                description: sphere.line_description.clone(),
            });
        } else {
            let passage = data.passages.get(&n.to_string())?;
            steps.push(VenusStep {
                n,
                kind: passage.kind.clone(),
                title: passage.title.clone(),
                gates: passage.gates.clone(),
                sphere: None,
                keys: passage
                    .gates
                    .iter()
                    .map(|gate| build_key(*gate, db))
                    .collect(),
                description: if with_descriptions {
                    passage.description.clone()
                } else {
                    String::new()
                },
            });
        }
    }

    let practice = data.practice.as_ref().map(|practice| VenusPractice {
        phases: practice.phases.clone(),
        phases_description: if with_descriptions {
            practice.phases_description.clone()
        } else {
            String::new()
        },
        description: if with_descriptions {
            practice.description.clone()
        } else {
            String::new()
        },
    });

    Some(VenusSequence {
        spheres,
        steps,
        practice,
    })
}

fn build_key(gate: u8, db: &HdDatabase) -> VenusKey {
    let gene_key = db
        .gates
        .get(&gate.to_string())
        .and_then(|g| g.gene_key.as_ref());

    VenusKey {
        gate,
        name: gene_key.and_then(|gk| gk.name.clone()).unwrap_or_default(),
        shadow: gene_key
            .and_then(|gk| gk.shadow.as_ref())
            .and_then(|shadow| shadow.name.clone()),
        gift: gene_key
            .and_then(|gk| gk.gift.as_ref())
            .and_then(|gift| gift.name.clone()),
        siddhi: gene_key
            .and_then(|gk| gk.siddhi.as_ref())
            .and_then(|siddhi| siddhi.name.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc;
    use crate::scenario::ContentNeeds;

    #[test]
    fn reference_data_covers_every_sphere_and_step() {
        for lang in ["ru", "en", "es"] {
            let data = database::get_venus_sequence(lang);
            for (key, _, _) in SPHERES {
                let sphere = data
                    .spheres
                    .get(key)
                    .unwrap_or_else(|| panic!("missing sphere data: {lang}/{key}"));
                assert_eq!(
                    sphere.lines.len(),
                    6,
                    "sphere {lang}/{key} must have 6 lines"
                );
                assert!(!sphere.question.is_empty());
                assert!(!sphere.description.is_empty());
            }
            for n in 11..=23u8 {
                let is_sphere = STEP_SPHERES.iter().any(|(step, _)| *step == n);
                if !is_sphere {
                    let passage = data
                        .passages
                        .get(&n.to_string())
                        .unwrap_or_else(|| panic!("missing passage data: {lang}/{n}"));
                    assert!(!passage.gates.is_empty());
                }
            }
        }
    }

    #[test]
    fn builds_six_spheres_and_thirteen_steps() {
        let chart = calc::build_chart(1986, 5, 19, 12, 0, 6.0, ContentNeeds::full(), "ru");
        let venus = chart.venus.expect("venus sequence must be built");
        assert_eq!(venus.spheres.len(), 6);
        assert_eq!(venus.steps.len(), 13);
        assert_eq!(venus.steps.first().map(|s| s.n), Some(11));
        assert_eq!(venus.steps.last().map(|s| s.n), Some(23));
        assert!(venus.spheres.iter().all(|s| (1..=6).contains(&s.line)));
    }
}
