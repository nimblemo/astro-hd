use crate::astro_calc::{self, HdPlanet};
use crate::circuit_score;
use crate::data::centers::{self, Center};
use crate::data::channels::{self, ChannelDef};
use crate::data::database::{self, HdDatabase};
use crate::data::gates;
use crate::models::*;
use crate::scenario::ContentNeeds;
use std::collections::{HashMap, HashSet};

#[allow(clippy::too_many_arguments)]
pub fn build_chart(
    year: i32,
    month: u8,
    day: u8,
    hour: u8,
    min: u8,
    utc_offset: f64,
    needs: ContentNeeds,
    lang: &str,
) -> HdChart {
    let db = database::get_database(lang);

    // Positions are computed in Terrestrial Time; the entered date is UT.
    let personality_ut_jd = astro_calc::calc_julian_day(year, month, day, hour, min, utc_offset);
    let personality_jd = astro_calc::julian_day_tt(year, month, personality_ut_jd);
    let personality_positions = astro_calc::calc_planet_positions(personality_jd);

    let sun_pos = personality_positions
        .iter()
        .find(|p| p.planet == HdPlanet::Sun)
        .unwrap();
    let design_jd = astro_calc::find_design_jd(personality_jd, sun_pos.ecliptic_lng);

    let design_positions = astro_calc::calc_planet_positions(design_jd);

    let pers_gates: Vec<_> = personality_positions
        .iter()
        .map(|p| (p.planet, gates::degree_to_gate(p.ecliptic_lng)))
        .collect();
    let des_gates: Vec<_> = design_positions
        .iter()
        .map(|p| (p.planet, gates::degree_to_gate(p.ecliptic_lng)))
        .collect();

    let mut all_active_gates: Vec<u8> = Vec::new();
    for (_, gp) in &pers_gates {
        all_active_gates.push(gp.gate);
    }
    for (_, gp) in &des_gates {
        all_active_gates.push(gp.gate);
    }
    all_active_gates.sort();
    all_active_gates.dedup();

    let active_channels = channels::find_active_channels(&all_active_gates);
    let active_channels = channels::unique_channels(active_channels);

    let defined_centers = find_defined_centers(&active_channels);
    let definition_groups = connected_centers(&defined_centers, &active_channels);
    let group_of: HashMap<Center, usize> = definition_groups
        .iter()
        .enumerate()
        .flat_map(|(index, centers)| centers.iter().map(move |c| (*c, index)))
        .collect();
    let definition = if needs.definition {
        Some(build_definition(
            db,
            &all_active_gates,
            &active_channels,
            &definition_groups,
            &group_of,
            needs.definition_descriptions,
        ))
    } else {
        None
    };
    let type_key = determine_type(&defined_centers, &active_channels);
    let type_meta = db.types.get(&type_key);
    let hd_type = type_meta
        .map(|m| m.name.clone())
        .unwrap_or_else(|| type_key.clone());
    let type_description = if needs.core_descriptions {
        type_meta.map(|m| m.description.clone())
    } else {
        None
    };
    let type_signature = if needs.core_descriptions {
        type_meta
            .map(|m| m.signature.clone())
            .filter(|s| !s.is_empty())
    } else {
        None
    };
    let type_not_self = if needs.core_descriptions {
        type_meta
            .map(|m| m.not_self.clone())
            .filter(|s| !s.is_empty())
    } else {
        None
    };
    let type_aura = if needs.core_descriptions {
        type_meta.map(|m| m.aura.clone()).filter(|s| !s.is_empty())
    } else {
        None
    };
    let type_population = if needs.core_descriptions {
        type_meta
            .map(|m| m.population_share.clone())
            .filter(|s| !s.is_empty())
    } else {
        None
    };

    let authority_key = determine_authority(&defined_centers);
    let authority_meta = db.authorities.get(&authority_key);
    let authority = authority_meta
        .map(|m| m.name.clone())
        .unwrap_or_else(|| authority_key.clone());
    let authority_description = if needs.core_descriptions {
        authority_meta.map(|m| m.description.clone())
    } else {
        None
    };
    let authority_timeframe = if needs.core_descriptions {
        authority_meta
            .map(|m| m.timeframe.clone())
            .filter(|s| !s.is_empty())
    } else {
        None
    };
    let authority_questions = if needs.core_descriptions {
        authority_meta
            .map(|m| m.questions.clone())
            .filter(|q| !q.is_empty())
    } else {
        None
    };
    let authority_avoid = if needs.core_descriptions {
        authority_meta
            .map(|m| m.avoid.clone())
            .filter(|s| !s.is_empty())
    } else {
        None
    };

    let strategy = determine_strategy_localized(&type_key);
    let strategy_description = if needs.core_descriptions {
        db.strategies.get(&type_key).cloned()
    } else {
        None
    };

    let pers_sun_gp = pers_gates
        .iter()
        .find(|(p, _)| *p == HdPlanet::Sun)
        .unwrap();
    let des_sun_gp = des_gates.iter().find(|(p, _)| *p == HdPlanet::Sun).unwrap();
    let profile_key = format!("{}/{}", pers_sun_gp.1.line, des_sun_gp.1.line);
    let profile_meta = db.profiles.get(&profile_key);
    let profile = profile_meta
        .map(|m| m.name.clone())
        .unwrap_or_else(|| profile_key.clone());
    let profile_description = if needs.core_descriptions {
        profile_meta.map(|m| m.description.clone())
    } else {
        None
    };
    let profile_lines = if needs.core_descriptions {
        let build = |side: &str, line: u8| {
            db.lines.get(&line.to_string()).map(|l| ProfileLineInfo {
                side: side.to_string(),
                line,
                name: l.name.clone(),
                theme: Some(l.theme.clone()).filter(|s| !s.is_empty()),
                not_self: Some(l.not_self.clone()).filter(|s| !s.is_empty()),
            })
        };
        let lines: Vec<ProfileLineInfo> = [
            build("personality", pers_sun_gp.1.line),
            build("design", des_sun_gp.1.line),
        ]
        .into_iter()
        .flatten()
        .collect();
        if lines.is_empty() {
            None
        } else {
            Some(lines)
        }
    } else {
        None
    };

    let pers_earth_gp = pers_gates
        .iter()
        .find(|(p, _)| *p == HdPlanet::Earth)
        .unwrap();
    let des_earth_gp = des_gates
        .iter()
        .find(|(p, _)| *p == HdPlanet::Earth)
        .unwrap();

    let angle_key = match profile_key.as_str() {
        "1/3" | "1/4" | "2/4" | "2/5" | "3/5" | "3/6" | "4/6" => "right_angle",
        "4/1" => "juxtaposition",
        "5/1" | "5/2" | "6/2" | "6/3" => "left_angle",
        _ => "right_angle", // Fallback
    };

    let cross_db_key_opt = find_cross_key_in_db(db, &pers_sun_gp.1.gate.to_string(), angle_key);

    let (cross_name, cross_desc) = if let Some(ref key) = cross_db_key_opt {
        let meta = db.crosses.get(key);
        (
            meta.map(|m| m.name.clone()),
            if needs.incarnation_descriptions {
                meta.map(|m| m.description.clone())
                    .filter(|d| !d.is_empty())
            } else {
                None
            },
        )
    } else {
        (None, None)
    };

    let cross_description = cross_desc;

    let incarnation_cross = if let Some(name) = cross_name {
        format!(
            "{} ({}/{} | {}/{})",
            name, pers_sun_gp.1.gate, pers_earth_gp.1.gate, des_sun_gp.1.gate, des_earth_gp.1.gate
        )
    } else {
        // Fallback name generation (Localized)
        let angle_name = match angle_key {
            "right_angle" => rust_i18n::t!("angle.right_angle").to_string(),
            "juxtaposition" => rust_i18n::t!("angle.juxtaposition").to_string(),
            "left_angle" => rust_i18n::t!("angle.left_angle").to_string(),
            _ => "".to_string(),
        };

        rust_i18n::t!(
            "cross.default_fmt",
            angle = angle_name,
            p_sun = pers_sun_gp.1.gate,
            p_earth = pers_earth_gp.1.gate,
            d_sun = des_sun_gp.1.gate,
            d_earth = des_earth_gp.1.gate
        )
        .to_string()
    };

    let pers_sun_color = pers_sun_gp.1.color;
    let motivation = if needs.variables {
        db.motivation.as_ref().map(|m| {
            let desc = m
                .colors
                .get(&pers_sun_color.to_string())
                .cloned()
                .unwrap_or_default();
            vec![InfoItem {
                label: format!("{} {}:", rust_i18n::t!("cli.label.color"), pers_sun_color),
                description: desc,
                planets: None,
                gate_id: None,
                gate_name: None,
            }]
        })
    } else {
        None
    };

    let des_node_gp = des_gates.iter().find(|(p, _)| *p == HdPlanet::NorthNode);
    let environment = if !needs.variables {
        None
    } else if let Some((_, node)) = des_node_gp {
        db.environment.as_ref().map(|e| {
            let desc = e
                .colors
                .get(&node.color.to_string())
                .cloned()
                .unwrap_or_default();
            vec![InfoItem {
                label: format!("{} {}:", rust_i18n::t!("cli.label.color"), node.color),
                description: desc,
                planets: None,
                gate_id: None,
                gate_name: None,
            }]
        })
    } else {
        None
    };

    let des_sun_color = des_sun_gp.1.color;
    let des_sun_tone = des_sun_gp.1.tone;
    let diet = if needs.variables {
        db.diet.as_ref().map(|d| {
            let c_desc = d
                .colors
                .get(&des_sun_color.to_string())
                .cloned()
                .unwrap_or_default();
            let mut items = vec![InfoItem {
                label: format!("{} {}:", rust_i18n::t!("cli.label.color"), des_sun_color),
                description: c_desc,
                planets: None,
                gate_id: None,
                gate_name: None,
            }];

            if let Some(t_desc) = d.tones.get(&des_sun_tone.to_string()) {
                items.push(InfoItem {
                    label: format!("{} {}:", rust_i18n::t!("cli.label.tone"), des_sun_tone),
                    description: t_desc.clone(),
                    planets: None,
                    gate_id: None,
                    gate_name: None,
                });
            } else {
                items.push(InfoItem {
                    label: format!("{} {}:", rust_i18n::t!("cli.label.tone"), des_sun_tone),
                    description: "".to_string(),
                    planets: None,
                    gate_id: None,
                    gate_name: None,
                });
            }
            items
        })
    } else {
        None
    };

    let pers_node_gp = pers_gates.iter().find(|(p, _)| *p == HdPlanet::NorthNode);
    let vision = if !needs.variables {
        None
    } else if let Some((_, node)) = pers_node_gp {
        db.vision.as_ref().map(|v| {
            let desc = v
                .colors
                .get(&node.color.to_string())
                .cloned()
                .unwrap_or_default();
            vec![InfoItem {
                label: format!("{} {}:", rust_i18n::t!("cli.label.color"), node.color),
                description: desc,
                planets: None,
                gate_id: None,
                gate_name: None,
            }]
        })
    } else {
        None
    };

    let mut fears = Vec::new();
    let mut sexualities = Vec::new();
    let mut loves = Vec::new();
    if needs.fear {
        if let Some(f) = db.fears.get(&pers_sun_color.to_string()) {
            fears.push(InfoItem {
                label: format!(
                    "{} {}:",
                    rust_i18n::t!("cli.label.motivation"),
                    pers_sun_color
                ),
                description: f.clone(),
                planets: None,
                gate_id: None,
                gate_name: None,
            });
        }
    }

    if needs.fear || needs.sexuality || needs.love {
        for gate_id in &all_active_gates {
            if let Some(gate_data) = db.gates.get(&gate_id.to_string()) {
                let mut planets = HashSet::new();
                for (planet, gate) in &pers_gates {
                    if gate.gate == *gate_id {
                        planets.insert(PlanetShortInfo {
                            name: planet.name(),
                            symbol: planet.symbol(),
                        });
                    }
                }
                for (planet, gate) in &des_gates {
                    if gate.gate == *gate_id {
                        planets.insert(PlanetShortInfo {
                            name: planet.name(),
                            symbol: planet.symbol(),
                        });
                    }
                }
                let planets = if planets.is_empty() {
                    None
                } else {
                    Some(planets)
                };

                let gate_name = &gate_data.name;
                let gate_label = format!(
                    "{} {} ({}):",
                    rust_i18n::t!("cli.label.gate"),
                    gate_id,
                    gate_name
                );

                if needs.fear {
                    if let Some(f) = &gate_data.fear {
                        fears.push(InfoItem {
                            label: gate_label.clone(),
                            description: f.clone(),
                            planets: planets.clone(),
                            gate_id: Some(*gate_id),
                            gate_name: Some(gate_name.clone()),
                        });
                    }
                }
                if needs.sexuality {
                    if let Some(s) = &gate_data.sexuality {
                        sexualities.push(InfoItem {
                            label: gate_label.clone(),
                            description: s.clone(),
                            planets: planets.clone(),
                            gate_id: Some(*gate_id),
                            gate_name: Some(gate_name.clone()),
                        });
                    }
                }
                if needs.love {
                    if let Some(l) = &gate_data.love {
                        loves.push(InfoItem {
                            label: gate_label.clone(),
                            description: l.clone(),
                            planets: planets.clone(),
                            gate_id: Some(*gate_id),
                            gate_name: Some(gate_name.clone()),
                        });
                    }
                }
            }
        }
    }

    let fear = if fears.is_empty() { None } else { Some(fears) };
    let sexuality = if sexualities.is_empty() {
        None
    } else {
        Some(sexualities)
    };
    let love = if loves.is_empty() { None } else { Some(loves) };

    let personality = build_planet_positions(&pers_gates, db, needs.gate_descriptions);
    let design = build_planet_positions(&des_gates, db, needs.gate_descriptions);

    let circuit_scores = if needs.circuit_scores {
        Some(circuit_score::calculate_circuit_scores(
            &pers_gates,
            &des_gates,
            &active_channels,
            db,
        ))
    } else {
        None
    };

    let gene_keys = if needs.gene_keys {
        let keys = build_gene_keys(
            &all_active_gates,
            &pers_gates,
            &des_gates,
            db,
            needs.gene_key_descriptions,
        );
        if keys.is_empty() {
            None
        } else {
            Some(keys)
        }
    } else {
        None
    };

    let incarnation_gates = if needs.incarnation {
        Some(build_incarnation_gates(
            pers_sun_gp,
            pers_earth_gp,
            des_sun_gp,
            des_earth_gp,
            db,
            needs.incarnation_descriptions,
        ))
    } else {
        None
    };

    let venus = if needs.venus {
        crate::venus::build_venus_sequence(
            &pers_gates,
            &des_gates,
            db,
            lang,
            needs.venus_descriptions,
        )
    } else {
        None
    };

    let channel_infos: Vec<ChannelInfo> = active_channels
        .iter()
        .map(|ch| {
            let (min, max) = if ch.gate_a < ch.gate_b {
                (ch.gate_a, ch.gate_b)
            } else {
                (ch.gate_b, ch.gate_a)
            };
            let key_min_max = format!("{}-{}", min, max);
            let key_max_min = format!("{}-{}", max, min);

            let ch_data = db
                .channels
                .get(&key_min_max)
                .or_else(|| db.channels.get(&key_max_min));

            let (circuit, sub_circuit) = channel_circuit_names(
                db,
                ch_data.and_then(|c| c.circuit.as_deref()),
                ch_data.and_then(|c| c.sub_circuit.as_deref()),
            );

            ChannelInfo {
                key: key_min_max.clone(),
                name: ch_data
                    .and_then(|c| c.name.clone())
                    .unwrap_or_else(|| key_min_max.clone()),
                center_a: center_name(db, ch.center_a),
                center_b: center_name(db, ch.center_b),
                circuit,
                sub_circuit,
                description: if needs.channel_descriptions {
                    ch_data.map(|c| c.description.clone())
                } else {
                    None
                },
            }
        })
        .collect();

    let center_infos: Vec<CenterInfo> = Center::all()
        .iter()
        .map(|c| {
            let defined = defined_centers.contains(c);
            let center_key = c.key(); // English key: "head", "ajna"
            let center_data_opt = db.centers.get(center_key);

            let name = center_data_opt
                .map(|d| d.name.clone())
                .unwrap_or_else(|| center_key.to_string());

            let (
                description,
                defined_meaning,
                open_meaning,
                not_self,
                biology,
                center_type,
                behavior_normal,
                behavior_distorted,
            ) = if needs.center_behavior {
                if let Some(cb) = center_data_opt {
                    (
                        Some(cb.description.clone()).filter(|d| !d.is_empty()),
                        Some(cb.defined_meaning.clone()).filter(|d| !d.is_empty()),
                        Some(cb.open_meaning.clone()).filter(|d| !d.is_empty()),
                        Some(cb.not_self.clone()).filter(|d| !d.is_empty()),
                        Some(cb.biology.clone()).filter(|d| !d.is_empty()),
                        Some(cb.center_type.clone()).filter(|d| !d.is_empty()),
                        Some(cb.normal.clone()),
                        Some(cb.distorted.clone()),
                    )
                } else {
                    (None, None, None, None, None, None, None, None)
                }
            } else {
                (None, None, None, None, None, None, None, None)
            };

            let gates = centers::gates_for_center(c)
                .into_iter()
                .filter(|g| all_active_gates.contains(g))
                .collect();
            let channels = active_channels
                .iter()
                .filter(|ch| ch.center_a == *c || ch.center_b == *c)
                .map(|ch| ch.key())
                .collect();

            CenterInfo {
                name,
                key: center_key.to_string(),
                defined,
                description,
                defined_meaning,
                open_meaning,
                not_self,
                biology,
                center_type,
                gates,
                channels,
                definition_group: group_of.get(c).copied(),
                behavior_normal,
                behavior_distorted,
            }
        })
        .collect();

    let business = if needs.business {
        let mut biz = Vec::new();
        for gate_id in &all_active_gates {
            if let Some(gate_data) = db.gates.get(&gate_id.to_string()) {
                if let Some(b) = &gate_data.business {
                    // Find planets
                    let mut planets = HashSet::new();
                    for (planet, gate) in &pers_gates {
                        if gate.gate == *gate_id {
                            planets.insert(PlanetShortInfo {
                                name: planet.name(),
                                symbol: planet.symbol(),
                            });
                        }
                    }
                    for (planet, gate) in &des_gates {
                        if gate.gate == *gate_id {
                            planets.insert(PlanetShortInfo {
                                name: planet.name(),
                                symbol: planet.symbol(),
                            });
                        }
                    }
                    let planets = if planets.is_empty() {
                        None
                    } else {
                        Some(planets)
                    };

                    let gate_name = &gate_data.name;
                    let gate_label = format!(
                        "{} {} ({}):",
                        rust_i18n::t!("cli.label.gate"),
                        gate_id,
                        gate_name
                    );

                    biz.push(InfoItem {
                        label: gate_label,
                        description: b.clone(),
                        planets,
                        gate_id: Some(*gate_id),
                        gate_name: Some(gate_name.clone()),
                    });
                }
            }
        }
        if biz.is_empty() {
            None
        } else {
            Some(biz)
        }
    } else {
        None
    };

    HdChart {
        birth_date: format!(
            "{}{:04}-{:02}-{:02}",
            if year < 0 { "-" } else { "" },
            year.unsigned_abs(),
            month,
            day
        ),
        birth_time: format!("{:02}:{:02}", hour, min),
        utc_offset,
        hd_type,
        type_description,
        type_signature,
        type_not_self,
        type_aura,
        type_population,
        profile,
        profile_description,
        profile_lines,
        authority,
        authority_description,
        authority_timeframe,
        authority_questions,
        authority_avoid,
        strategy,
        strategy_description,
        incarnation_cross,
        cross_description,
        incarnation_gates,
        personality,
        design,
        channels: channel_infos,
        centers: center_infos,
        definition,
        business,
        motivation,
        environment,
        diet,
        fear,
        sexuality,
        love,
        vision,
        gene_keys,
        circuit_scores,
        venus,
    }
}

fn build_gene_keys(
    active_gates: &[u8],
    pers_gates: &[(HdPlanet, gates::GatePosition)],
    des_gates: &[(HdPlanet, gates::GatePosition)],
    db: &HdDatabase,
    with_descriptions: bool,
) -> Vec<GeneKeyInfo> {
    // Order gates by the significance of the planet that activates them
    // (the same HD planet order as in the main planets table).
    let planet_order = HdPlanet::all();
    // The most significant planet activating a gate, if it is in the chart.
    let activating_planet = |gate_id: u8| -> Option<HdPlanet> {
        planet_order.iter().copied().find(|planet| {
            pers_gates
                .iter()
                .chain(des_gates.iter())
                .any(|(p, gp)| p == planet && gp.gate == gate_id)
        })
    };

    let mut gates_with_rank: Vec<(usize, u8)> = active_gates
        .iter()
        .map(|gate_id| {
            let rank = activating_planet(*gate_id)
                .and_then(|planet| planet_order.iter().position(|p| *p == planet))
                .unwrap_or(usize::MAX);
            (rank, *gate_id)
        })
        .collect();
    gates_with_rank.sort();

    gates_with_rank
        .into_iter()
        .filter_map(|(_, gate_id)| {
            let mut gene_key = build_gene_key(gate_id, db, with_descriptions)?;
            if let Some(planet) = activating_planet(gate_id) {
                gene_key.planet = Some(planet.name());
                gene_key.planet_symbol = Some(planet.symbol());
            }
            Some(gene_key)
        })
        .collect()
}

fn build_gene_key(gate_id: u8, db: &HdDatabase, with_descriptions: bool) -> Option<GeneKeyInfo> {
    let gene_key = db
        .gates
        .get(&gate_id.to_string())
        .and_then(|g| g.gene_key.as_ref())?;

    Some(GeneKeyInfo {
        gate: gate_id,
        key: gate_id,
        name: gene_key.name.clone().unwrap_or_default(),
        planet: None,
        planet_symbol: None,
        partner: gene_key.partner,
        shadow: gene_key.shadow.as_ref().map(|shadow| GeneKeyShadow {
            name: shadow.name.clone().unwrap_or_default(),
            description: if with_descriptions {
                shadow.description.clone()
            } else {
                None
            },
            suppressed: shadow
                .suppressed
                .as_ref()
                .map(|a| build_gene_key_aspect(a, with_descriptions)),
            reactive: shadow
                .reactive
                .as_ref()
                .map(|a| build_gene_key_aspect(a, with_descriptions)),
        }),
        gift: gene_key
            .gift
            .as_ref()
            .map(|a| build_gene_key_aspect(a, with_descriptions)),
        siddhi: gene_key
            .siddhi
            .as_ref()
            .map(|a| build_gene_key_aspect(a, with_descriptions)),
    })
}

fn build_incarnation_gates(
    pers_sun: &(HdPlanet, gates::GatePosition),
    pers_earth: &(HdPlanet, gates::GatePosition),
    des_sun: &(HdPlanet, gates::GatePosition),
    des_earth: &(HdPlanet, gates::GatePosition),
    db: &HdDatabase,
    with_descriptions: bool,
) -> Vec<IncarnationGateInfo> {
    [
        ("personality", pers_sun),
        ("personality", pers_earth),
        ("design", des_sun),
        ("design", des_earth),
    ]
    .into_iter()
    .map(|(side, (planet, gp))| {
        let gate_data = db.gates.get(&gp.gate.to_string());
        IncarnationGateInfo {
            side: side.to_string(),
            planet: planet.name(),
            planet_symbol: planet.symbol(),
            gate: gp.gate,
            line: gp.line,
            gate_name: gate_data.map(|g| g.name.clone()),
            gate_description: if with_descriptions {
                gate_data.map(|g| g.description.clone())
            } else {
                None
            },
            gene_key: build_gene_key(gp.gate, db, with_descriptions),
        }
    })
    .collect()
}

fn build_gene_key_aspect(
    aspect: &crate::data::database::GeneKeyAspect,
    with_description: bool,
) -> GeneKeyAspect {
    GeneKeyAspect {
        name: aspect.name.clone().unwrap_or_default(),
        description: if with_description {
            aspect.description.clone()
        } else {
            None
        },
    }
}

fn build_planet_positions(
    positions: &[(HdPlanet, gates::GatePosition)],
    db: &HdDatabase,
    with_descriptions: bool,
) -> Vec<PlanetPosition> {
    positions
        .iter()
        .enumerate()
        .map(|(idx, (planet, gp))| {
            let (zodiac_key, zodiac_degree) = gates::degree_to_zodiac(gp.degree);
            let zodiac_symbol = zodiac_symbol_from_key(&zodiac_key);
            let zodiac_key_str = format!("zodiac.{}", zodiac_key);
            let zodiac_sign = rust_i18n::t!(&zodiac_key_str).to_string();

            let gate_name = db.gates.get(&gp.gate.to_string()).map(|g| g.name.clone());

            let (gate_description, line_description) = if with_descriptions {
                let g_desc = db
                    .gates
                    .get(&gp.gate.to_string())
                    .map(|g| g.description.clone());
                let l_key = format!("{}", gp.line); // JSON lines are "1", "2"...
                let l_desc = db
                    .gates
                    .get(&gp.gate.to_string())
                    .and_then(|g| g.lines.get(&l_key))
                    .cloned();
                (g_desc, l_desc)
            } else {
                (None, None)
            };

            PlanetPosition {
                planet: planet.name(),
                index: idx,
                longitude: gp.degree,
                degree: (gp.degree * 100.0).round() / 100.0,
                zodiac_sign,
                zodiac_symbol,
                planet_symbol: planet.symbol(),
                zodiac_degree: (zodiac_degree * 100.0).round() / 100.0,
                gate: gp.gate,
                line: gp.line,
                color: gp.color,
                tone: gp.tone,
                base: gp.base,
                gate_name,
                gate_description,
                line_description,
                planet_meaning: if with_descriptions {
                    db.planets
                        .get(planet.key())
                        .map(|p| p.meaning.clone())
                        .filter(|m| !m.is_empty())
                } else {
                    None
                },
            }
        })
        .collect()
}

fn zodiac_symbol_from_key(key: &str) -> String {
    match key {
        "aries" => "♈",
        "taurus" => "♉",
        "gemini" => "♊",
        "cancer" => "♋",
        "leo" => "♌",
        "virgo" => "♍",
        "libra" => "♎",
        "scorpio" => "♏",
        "sagittarius" => "♐",
        "capricorn" => "♑",
        "aquarius" => "♒",
        "pisces" => "♓",
        _ => "",
    }
    .to_string()
}

/// Connected areas of defined centers: one area per definition group.
fn connected_centers(defined: &HashSet<Center>, channels: &[ChannelDef]) -> Vec<Vec<Center>> {
    let order = |c: &Center| {
        Center::all()
            .iter()
            .position(|x| x == c)
            .unwrap_or(usize::MAX)
    };
    let mut seen: HashSet<Center> = HashSet::new();
    let mut groups: Vec<Vec<Center>> = Vec::new();

    for center in Center::all() {
        if !defined.contains(center) || seen.contains(center) {
            continue;
        }

        let mut stack = vec![*center];
        let mut group = Vec::new();
        while let Some(current) = stack.pop() {
            if !seen.insert(current) {
                continue;
            }
            group.push(current);
            for ch in channels {
                if ch.center_a == current && defined.contains(&ch.center_b) {
                    stack.push(ch.center_b);
                }
                if ch.center_b == current && defined.contains(&ch.center_a) {
                    stack.push(ch.center_a);
                }
            }
        }

        group.sort_by_key(order);
        groups.push(group);
    }

    groups
}

/// Definition type, its groups, bridges between them and hanging gates.
fn build_definition(
    db: &HdDatabase,
    active_gates: &[u8],
    active_channels: &[ChannelDef],
    groups: &[Vec<Center>],
    group_of: &HashMap<Center, usize>,
    with_description: bool,
) -> DefinitionInfo {
    let kind = match groups.len() {
        0 => "none",
        1 => "single",
        2 => "split",
        3 => "triple_split",
        _ => "quadruple_split",
    };
    let meta = db.definitions.get(kind);
    let name = meta
        .map(|m| m.name.clone())
        .unwrap_or_else(|| kind.to_string());
    let description = if with_description {
        meta.map(|m| m.description.clone())
    } else {
        None
    };

    let definition_groups: Vec<DefinitionGroup> = groups
        .iter()
        .enumerate()
        .map(|(index, group_centers)| {
            let mut gates: Vec<u8> = group_centers
                .iter()
                .flat_map(centers::gates_for_center)
                .filter(|g| active_gates.contains(g))
                .collect();
            gates.sort_unstable();

            let channels = active_channels
                .iter()
                .filter(|ch| group_of.get(&ch.center_a) == Some(&index))
                .map(|ch| ch.key())
                .collect();

            DefinitionGroup {
                index,
                centers: group_centers.iter().map(|c| center_name(db, *c)).collect(),
                gates,
                channels,
            }
        })
        .collect();

    let unique_channels = channels::unique_channels(channels::all_channels());
    let mut bridges = Vec::new();
    let mut hanging_gates = Vec::new();

    for gate in active_gates {
        for ch in &unique_channels {
            let (own_center, partner_gate, partner_center) = if ch.gate_a == *gate {
                (ch.center_a, ch.gate_b, ch.center_b)
            } else if ch.gate_b == *gate {
                (ch.center_b, ch.gate_a, ch.center_a)
            } else {
                continue;
            };
            if active_gates.contains(&partner_gate) {
                continue;
            }

            let channel_key = ch.key();
            let channel_name = channel_data(db, ch.gate_a, ch.gate_b)
                .and_then(|d| d.name.clone())
                .unwrap_or_else(|| channel_key.clone());
            let connects_groups = match (group_of.get(&own_center), group_of.get(&partner_center)) {
                (Some(a), Some(b)) if a != b => Some((*a, *b)),
                _ => None,
            };
            let info = HangingGateInfo {
                gate: *gate,
                gate_name: gate_name(db, *gate),
                center: center_name(db, own_center),
                partner_gate,
                partner_center: center_name(db, partner_center),
                channel: channel_key,
                channel_name,
                connects_groups,
            };

            if connects_groups.is_some() {
                bridges.push(info);
            } else {
                hanging_gates.push(info);
            }
        }
    }
    bridges.sort_by(|a, b| a.channel.cmp(&b.channel));
    hanging_gates.sort_by_key(|h| (h.gate, h.channel.clone()));

    DefinitionInfo {
        kind: kind.to_string(),
        name,
        description,
        groups: definition_groups,
        bridges,
        hanging_gates,
    }
}

fn center_name(db: &HdDatabase, center: Center) -> String {
    db.centers
        .get(center.key())
        .map(|d| d.name.clone())
        .unwrap_or_else(|| center.key().to_string())
}

fn gate_name(db: &HdDatabase, gate: u8) -> String {
    db.gates
        .get(&gate.to_string())
        .map(|g| g.name.clone())
        .unwrap_or_else(|| gate.to_string())
}

fn channel_data(db: &HdDatabase, gate_a: u8, gate_b: u8) -> Option<&database::ChannelData> {
    let (min, max) = if gate_a < gate_b {
        (gate_a, gate_b)
    } else {
        (gate_b, gate_a)
    };
    db.channels
        .get(&format!("{}-{}", min, max))
        .or_else(|| db.channels.get(&format!("{}-{}", max, min)))
}

fn channel_circuit_names(
    db: &HdDatabase,
    circuit: Option<&str>,
    sub_circuit: Option<&str>,
) -> (Option<String>, Option<String>) {
    let Some(circuit_key) = circuit else {
        return (None, None);
    };
    let meta = db.circuits.get(circuit_key);
    let circuit_name = meta
        .map(|m| m.name.clone())
        .filter(|n| !n.is_empty())
        .or_else(|| Some(circuit_key.to_string()));
    let sub_circuit_name = sub_circuit.map(|key| {
        meta.and_then(|m| m.sub_circuits.get(key))
            .map(|s| s.name.clone())
            .unwrap_or_else(|| key.to_string())
    });
    (circuit_name, sub_circuit_name)
}

fn find_defined_centers(channels: &[ChannelDef]) -> HashSet<Center> {
    let mut defined = HashSet::new();
    for ch in channels {
        defined.insert(ch.center_a);
        defined.insert(ch.center_b);
    }
    defined
}

fn determine_type(defined: &HashSet<Center>, channels: &[ChannelDef]) -> String {
    let has_sacral = defined.contains(&Center::Sacral);
    let _has_throat = defined.contains(&Center::Throat);
    let motor_to_throat = has_motor_to_throat_connection(defined, channels);

    if defined.is_empty() {
        "reflector".to_string()
    } else if has_sacral && motor_to_throat {
        "manifesting_generator".to_string()
    } else if has_sacral {
        "generator".to_string()
    } else if motor_to_throat {
        "manifestor".to_string()
    } else {
        "projector".to_string()
    }
}

fn has_motor_to_throat_connection(defined: &HashSet<Center>, channels: &[ChannelDef]) -> bool {
    if !defined.contains(&Center::Throat) {
        return false;
    }

    let mut visited = HashSet::new();
    let mut stack = vec![Center::Throat];

    while let Some(current) = stack.pop() {
        if visited.contains(&current) {
            continue;
        }
        visited.insert(current);

        if current != Center::Throat && current.is_motor() {
            return true;
        }

        for ch in channels {
            if ch.center_a == current && defined.contains(&ch.center_b) {
                stack.push(ch.center_b);
            }
            if ch.center_b == current && defined.contains(&ch.center_a) {
                stack.push(ch.center_a);
            }
        }
    }

    false
}

fn determine_authority(defined: &HashSet<Center>) -> String {
    if defined.contains(&Center::SolarPlexus) {
        "emotional".to_string()
    } else if defined.contains(&Center::Sacral) {
        "sacral".to_string()
    } else if defined.contains(&Center::Spleen) {
        "splenic".to_string()
    } else if defined.contains(&Center::Heart) {
        "ego".to_string()
    } else if defined.contains(&Center::G) {
        "self_projected".to_string()
    } else if defined.contains(&Center::Throat) {
        "mental".to_string()
    } else {
        "lunar".to_string()
    }
}

fn determine_strategy_localized(hd_type_key: &str) -> String {
    match hd_type_key {
        "generator" => rust_i18n::t!("strategy.generator").to_string(),
        "manifesting_generator" => rust_i18n::t!("strategy.manifesting_generator").to_string(),
        "projector" => rust_i18n::t!("strategy.projector").to_string(),
        "manifestor" => rust_i18n::t!("strategy.manifestor").to_string(),
        "reflector" => rust_i18n::t!("strategy.reflector").to_string(),
        _ => rust_i18n::t!("strategy.unknown").to_string(),
    }
}

fn find_cross_key_in_db(
    db: &HdDatabase,
    sun_gate_id: &str,
    angle_key_part: &str,
) -> Option<String> {
    if let Some(gate_data) = db.gates.get(sun_gate_id) {
        for cross_key in &gate_data.crosses {
            if cross_key.contains(angle_key_part) {
                return Some(cross_key.clone());
            }
        }
        if let Some(first) = gate_data.crosses.first() {
            return Some(first.clone());
        }
    }
    None
}
