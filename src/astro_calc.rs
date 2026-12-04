/// Astronomical engine: planet position calculation via astro-rust
use astro::*;

/// Convert u8 month to time::Month
fn month_from_u8(m: u8) -> time::Month {
    match m {
        1 => time::Month::Jan,
        2 => time::Month::Feb,
        3 => time::Month::Mar,
        4 => time::Month::Apr,
        5 => time::Month::May,
        6 => time::Month::June,
        7 => time::Month::July,
        8 => time::Month::Aug,
        9 => time::Month::Sept,
        10 => time::Month::Oct,
        11 => time::Month::Nov,
        12 => time::Month::Dec,
        _ => panic!("Invalid month: {}", m),
    }
}

/// HD Planet names
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HdPlanet {
    Sun,
    Earth,
    Moon,
    NorthNode,
    SouthNode,
    Mercury,
    Venus,
    Mars,
    Jupiter,
    Saturn,
    Uranus,
    Neptune,
    Pluto,
}

impl HdPlanet {
    /// Stable English key used by the reference database.
    pub fn key(&self) -> &'static str {
        match self {
            HdPlanet::Sun => "Sun",
            HdPlanet::Earth => "Earth",
            HdPlanet::Moon => "Moon",
            HdPlanet::NorthNode => "NorthNode",
            HdPlanet::SouthNode => "SouthNode",
            HdPlanet::Mercury => "Mercury",
            HdPlanet::Venus => "Venus",
            HdPlanet::Mars => "Mars",
            HdPlanet::Jupiter => "Jupiter",
            HdPlanet::Saturn => "Saturn",
            HdPlanet::Uranus => "Uranus",
            HdPlanet::Neptune => "Neptune",
            HdPlanet::Pluto => "Pluto",
        }
    }

    pub fn symbol(&self) -> String {
        match self {
            HdPlanet::Sun => "☉",
            HdPlanet::Earth => "⊕",
            HdPlanet::Moon => "☾",
            HdPlanet::NorthNode => "☊",
            HdPlanet::SouthNode => "☋",
            HdPlanet::Mercury => "☿",
            HdPlanet::Venus => "♀",
            HdPlanet::Mars => "♂",
            HdPlanet::Jupiter => "♃",
            HdPlanet::Saturn => "♄",
            HdPlanet::Uranus => "♅",
            HdPlanet::Neptune => "♆",
            HdPlanet::Pluto => "♇",
        }
        .to_string()
    }

    pub fn name(&self) -> String {
        match self {
            HdPlanet::Sun => rust_i18n::t!("planet.Sun").to_string(),
            HdPlanet::Earth => rust_i18n::t!("planet.Earth").to_string(),
            HdPlanet::Moon => rust_i18n::t!("planet.Moon").to_string(),
            HdPlanet::NorthNode => rust_i18n::t!("planet.NorthNode").to_string(),
            HdPlanet::SouthNode => rust_i18n::t!("planet.SouthNode").to_string(),
            HdPlanet::Mercury => rust_i18n::t!("planet.Mercury").to_string(),
            HdPlanet::Venus => rust_i18n::t!("planet.Venus").to_string(),
            HdPlanet::Mars => rust_i18n::t!("planet.Mars").to_string(),
            HdPlanet::Jupiter => rust_i18n::t!("planet.Jupiter").to_string(),
            HdPlanet::Saturn => rust_i18n::t!("planet.Saturn").to_string(),
            HdPlanet::Uranus => rust_i18n::t!("planet.Uranus").to_string(),
            HdPlanet::Neptune => rust_i18n::t!("planet.Neptune").to_string(),
            HdPlanet::Pluto => rust_i18n::t!("planet.Pluto").to_string(),
        }
    }

    /// All planets in HD order
    #[allow(dead_code)]
    pub fn all() -> Vec<HdPlanet> {
        vec![
            HdPlanet::Sun,
            HdPlanet::Earth,
            HdPlanet::Moon,
            HdPlanet::NorthNode,
            HdPlanet::SouthNode,
            HdPlanet::Mercury,
            HdPlanet::Venus,
            HdPlanet::Mars,
            HdPlanet::Jupiter,
            HdPlanet::Saturn,
            HdPlanet::Uranus,
            HdPlanet::Neptune,
            HdPlanet::Pluto,
        ]
    }
}

/// Calculate Julian Day from date, time and UTC offset
pub fn calc_julian_day(year: i32, month: u8, day: u8, hour: u8, min: u8, utc_offset: f64) -> f64 {
    // Convert to UTC
    let total_hours = hour as f64 + min as f64 / 60.0 - utc_offset;

    let day_of_month = time::DayOfMonth {
        day,
        hr: total_hours.floor() as u8,
        min: ((total_hours.fract().abs()) * 60.0).floor() as u8,
        sec: 0.0,
        time_zone: 0.0,
    };

    // Day adjustment when crossing midnight
    let mut adj_year = year;
    let mut adj_month = month;

    if total_hours < 0.0 {
        // Previous day
        let (y, m, d) = prev_day(year, month, day);
        adj_year = y;
        adj_month = m;
        let adj_day = d;

        let corrected_hours = total_hours + 24.0;
        let day_of_month = time::DayOfMonth {
            day: adj_day,
            hr: corrected_hours.floor() as u8,
            min: ((corrected_hours.fract()) * 60.0).floor() as u8,
            sec: 0.0,
            time_zone: 0.0,
        };

        let date = time::Date {
            year: adj_year as i16,
            month: month_from_u8(adj_month),
            decimal_day: time::decimal_day(&day_of_month),
            cal_type: time::CalType::Gregorian,
        };
        return time::julian_day(&date);
    }

    if total_hours >= 24.0 {
        let (y, m, d) = next_day(year, month, day);
        adj_year = y;
        adj_month = m;
        let adj_day = d;

        let corrected_hours = total_hours - 24.0;
        let day_of_month = time::DayOfMonth {
            day: adj_day,
            hr: corrected_hours.floor() as u8,
            min: ((corrected_hours.fract()) * 60.0).floor() as u8,
            sec: 0.0,
            time_zone: 0.0,
        };

        let date = time::Date {
            year: adj_year as i16,
            month: month_from_u8(adj_month),
            decimal_day: time::decimal_day(&day_of_month),
            cal_type: time::CalType::Gregorian,
        };
        return time::julian_day(&date);
    }

    let date = time::Date {
        year: adj_year as i16,
        month: month_from_u8(adj_month),
        decimal_day: time::decimal_day(&day_of_month),
        cal_type: time::CalType::Gregorian,
    };
    time::julian_day(&date)
}

fn prev_day(year: i32, month: u8, day: u8) -> (i32, u8, u8) {
    if day > 1 {
        (year, month, day - 1)
    } else if month > 1 {
        let prev_month = month - 1;
        let days = days_in_month(year, prev_month);
        (year, prev_month, days)
    } else {
        (year - 1, 12, 31)
    }
}

fn next_day(year: i32, month: u8, day: u8) -> (i32, u8, u8) {
    let max = days_in_month(year, month);
    if day < max {
        (year, month, day + 1)
    } else if month < 12 {
        (year, month + 1, 1)
    } else {
        (year + 1, 1, 1)
    }
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Planet position calculation result
#[derive(Debug, Clone)]
pub struct PlanetCalcResult {
    pub planet: HdPlanet,
    pub ecliptic_lng: f64, // in degrees
}

const ARCSEC_TO_DEG: f64 = 1.0 / 3600.0;
/// Aberration constant for the Sun (Meeus, Astronomical Algorithms 25.10).
const SOLAR_ABERRATION_ARCSEC: f64 = 20.4898;
/// Constant of annual aberration (Meeus, Astronomical Algorithms 23.2).
const ANNUAL_ABERRATION_ARCSEC: f64 = 20.49552;

/// Convert a UT Julian Day to Terrestrial Time (Julian Ephemeris Day).
///
/// The astro-rust algorithms expect TT/JDE, while dates entered by users are
/// UT. The difference reaches hours for ancient dates, which is significant
/// for the Moon and even for the Sun over millennia.
pub fn julian_day_tt(year: i32, month: u8, jd_ut: f64) -> f64 {
    time::julian_ephemeris_day(jd_ut, time::delta_t(year, month))
}

fn nutation_in_longitude_deg(jd_tt: f64) -> f64 {
    nutation::nutation(jd_tt).0.to_degrees()
}

/// Convert a mean-equinox-of-date longitude to the apparent longitude of date
/// by adding nutation and annual aberration.
fn apply_aberration_and_nutation(
    lng_deg: f64,
    lat_rad: f64,
    jd_tt: f64,
    sun_geo_lng_deg: f64,
) -> f64 {
    let aberration_arcsec =
        -ANNUAL_ABERRATION_ARCSEC * (sun_geo_lng_deg - lng_deg).to_radians().cos() / lat_rad.cos();
    normalize_deg(lng_deg + nutation_in_longitude_deg(jd_tt) + aberration_arcsec * ARCSEC_TO_DEG)
}

/// Apparent geocentric longitude of the Sun and its geometric longitude
/// (both in degrees, ecliptic of date).
fn sun_apparent_lng(jd_tt: f64) -> (f64, f64) {
    let (sun_ecl, rad_vec) = sun::geocent_ecl_pos(jd_tt);
    let geometric = normalize_deg(sun_ecl.long.to_degrees());
    let apparent = normalize_deg(
        geometric + nutation_in_longitude_deg(jd_tt)
            - SOLAR_ABERRATION_ARCSEC / rad_vec * ARCSEC_TO_DEG,
    );
    (apparent, geometric)
}

/// Calculate apparent geocentric ecliptic longitudes of all chart bodies.
///
/// `jd_tt` is Terrestrial Time (Julian Ephemeris Day), not UT.
pub fn calc_planet_positions(jd_tt: f64) -> Vec<PlanetCalcResult> {
    let mut results = Vec::new();

    // Earth (heliocentric, needed for recalculation)
    let (earth_l, earth_b, earth_r) = planet::heliocent_coords(&planet::Planet::Earth, jd_tt);

    // Sun (geocentric, apparent)
    let (sun_lng, sun_geo_lng) = sun_apparent_lng(jd_tt);

    results.push(PlanetCalcResult {
        planet: HdPlanet::Sun,
        ecliptic_lng: sun_lng,
    });

    // Earth = Sun + 180°
    let earth_lng = normalize_deg(sun_lng + 180.0);
    results.push(PlanetCalcResult {
        planet: HdPlanet::Earth,
        ecliptic_lng: earth_lng,
    });

    // Moon (geocentric, apparent: the lunar theory is already light-time
    // corrected; nutation turns the mean longitude into the apparent one)
    let (moon_ecl, _) = lunar::geocent_ecl_pos(jd_tt);
    let moon_lng = normalize_deg(moon_ecl.long.to_degrees() + nutation_in_longitude_deg(jd_tt));
    results.push(PlanetCalcResult {
        planet: HdPlanet::Moon,
        ecliptic_lng: moon_lng,
    });

    // Lunar nodes (true/osculating, as used by Human Design)
    let jc = time::julian_cent(jd_tt);
    let nn_lng =
        normalize_deg(lunar::true_ascend_node(jc).to_degrees() + nutation_in_longitude_deg(jd_tt));
    let sn_lng = normalize_deg(nn_lng + 180.0);
    results.push(PlanetCalcResult {
        planet: HdPlanet::NorthNode,
        ecliptic_lng: nn_lng,
    });
    results.push(PlanetCalcResult {
        planet: HdPlanet::SouthNode,
        ecliptic_lng: sn_lng,
    });

    // Inner and outer planets
    let planets_list = vec![
        (HdPlanet::Mercury, planet::Planet::Mercury),
        (HdPlanet::Venus, planet::Planet::Venus),
        (HdPlanet::Mars, planet::Planet::Mars),
        (HdPlanet::Jupiter, planet::Planet::Jupiter),
        (HdPlanet::Saturn, planet::Planet::Saturn),
        (HdPlanet::Uranus, planet::Planet::Uranus),
        (HdPlanet::Neptune, planet::Planet::Neptune),
    ];

    for (hd_planet, astro_planet) in &planets_list {
        // Light-time corrected geocentric position, then aberration + nutation
        let (ecl, _rad_vec) = planet::geocent_apprnt_ecl_coords(astro_planet, jd_tt);
        let lng = apply_aberration_and_nutation(ecl.long.to_degrees(), ecl.lat, jd_tt, sun_geo_lng);
        results.push(PlanetCalcResult {
            planet: *hd_planet,
            ecliptic_lng: lng,
        });
    }

    // Pluto (Meeus' theory is only valid for 1885–2099; outside that range
    // the position is an extrapolation, see `pluto_reliable`). Its
    // heliocentric coordinates are referred to J2000, so precess them to the
    // ecliptic of date before subtracting the Earth's position.
    let (pluto_l, pluto_b, pluto_r) = pluto::heliocent_pos(jd_tt);
    let (pluto_l_date, pluto_b_date) =
        precess::precess_ecl_coords(pluto_l, pluto_b, 2451545.0, jd_tt);
    let (pluto_ecl_lng, pluto_ecl_lat, _pluto_dist, _pluto_lt) = planet::geocent_geomet_ecl_coords(
        earth_l,
        earth_b,
        earth_r,
        pluto_l_date,
        pluto_b_date,
        pluto_r,
    );
    let pluto_lng = apply_aberration_and_nutation(
        pluto_ecl_lng.to_degrees(),
        pluto_ecl_lat,
        jd_tt,
        sun_geo_lng,
    );
    results.push(PlanetCalcResult {
        planet: HdPlanet::Pluto,
        ecliptic_lng: pluto_lng,
    });

    results
}

/// Whether the built-in Pluto theory is valid for the given year.
///
/// Meeus' Pluto series was fitted to the 1885–2099 interval. Human Design
/// charts outside it still get a value, but it is an extrapolation and can be
/// wrong by degrees.
pub fn pluto_reliable(year: i32) -> bool {
    (1885..=2099).contains(&year)
}

fn normalize_deg(deg: f64) -> f64 {
    let mut d = deg % 360.0;
    if d < 0.0 {
        d += 360.0;
    }
    d
}

/// Find the Julian Ephemeris Day when the apparent Sun was 88° earlier
/// (Design calculation).
pub fn find_design_jd(birth_jd_tt: f64, birth_sun_lng: f64) -> f64 {
    // Target Sun degree = birth_sun - 88°
    let target = normalize_deg(birth_sun_lng - 88.0);

    // Approximate Sun speed ~0.9856°/day
    // 88° ≈ 89.3 days ago
    let mut jd = birth_jd_tt - 89.3;

    // Iterative search (Newton-like method)
    for _ in 0..50 {
        let (current_lng, _) = sun_apparent_lng(jd);

        let mut diff = target - current_lng;
        // Handle crossing 0°/360°
        if diff > 180.0 {
            diff -= 360.0;
        }
        if diff < -180.0 {
            diff += 360.0;
        }

        if diff.abs() < 0.0001 {
            break;
        }

        // Correction: Sun moves ~0.9856°/day
        jd += diff / 0.9856;
    }

    jd
}

#[cfg(test)]
mod tests {
    use super::*;

    /// JPL Horizons `ObsEcLon` (apparent, ecliptic of date) at the given TT
    /// Julian day, used as the external reference.
    const HORIZONS: &[(f64, HdPlanet, f64)] = &[
        (625333.0, HdPlanet::Sun, 282.2427323),
        (625333.0, HdPlanet::Moon, 84.5839824),
        (625333.0, HdPlanet::Mercury, 282.4336878),
        (625333.0, HdPlanet::Venus, 314.4328144),
        (1355818.0, HdPlanet::Sun, 281.8571722),
        (1355818.0, HdPlanet::Moon, 279.2173815),
        (1355818.0, HdPlanet::Mercury, 276.4854181),
        (1355818.0, HdPlanet::Venus, 314.3983536),
        (1721060.0, HdPlanet::Sun, 281.0358982),
        (1721060.0, HdPlanet::Moon, 11.7199362),
        (1721060.0, HdPlanet::Mercury, 273.8697738),
        (1721060.0, HdPlanet::Venus, 242.0331331),
        (2086308.0, HdPlanet::Sun, 286.2838991),
        (2086308.0, HdPlanet::Moon, 197.1656040),
        (2086308.0, HdPlanet::Mercury, 281.5649612),
        (2086308.0, HdPlanet::Venus, 320.3562056),
        (2299161.0, HdPlanet::Sun, 201.7290506),
        (2299161.0, HdPlanet::Moon, 72.5726532),
        (2299161.0, HdPlanet::Mercury, 196.3107468),
        (2299161.0, HdPlanet::Venus, 167.7380690),
        (2415021.0, HdPlanet::Sun, 280.6632438),
        (2415021.0, HdPlanet::Moon, 279.6166444),
        (2415021.0, HdPlanet::Mercury, 259.6393121),
        (2415021.0, HdPlanet::Venus, 306.9961133),
        (2415021.0, HdPlanet::Mars, 284.2529856),
        (2415021.0, HdPlanet::Jupiter, 241.2335505),
        (2415021.0, HdPlanet::Saturn, 267.7748853),
        (2415021.0, HdPlanet::Uranus, 250.1667896),
        (2415021.0, HdPlanet::Neptune, 85.2050792),
        (2415021.0, HdPlanet::Pluto, 75.2427821),
        (2451545.0, HdPlanet::Sun, 280.3681519),
        (2451545.0, HdPlanet::Moon, 223.3148557),
        (2451545.0, HdPlanet::Mercury, 271.8881138),
        (2451545.0, HdPlanet::Venus, 241.5648812),
        (2451545.0, HdPlanet::Mars, 327.9627159),
        (2451545.0, HdPlanet::Jupiter, 25.2530382),
        (2451545.0, HdPlanet::Saturn, 40.3956514),
        (2451545.0, HdPlanet::Uranus, 314.8091306),
        (2451545.0, HdPlanet::Neptune, 303.1929742),
        (2451545.0, HdPlanet::Pluto, 251.4547382),
    ];

    fn angular_diff_arcsec(a: f64, b: f64) -> f64 {
        let mut d = (a - b) % 360.0;
        if d > 180.0 {
            d -= 360.0;
        }
        if d < -180.0 {
            d += 360.0;
        }
        d.abs() * 3600.0
    }

    fn lng_of(positions: &[PlanetCalcResult], planet: HdPlanet) -> f64 {
        positions
            .iter()
            .find(|p| p.planet == planet)
            .unwrap()
            .ecliptic_lng
    }

    /// The abridged ELP-2000/82 lunar theory degrades over millennia; the
    /// ephemeris comparison shows up to ~10 arcminutes at 3000 BCE.
    fn tolerance_arcsec(jd_tt: f64, planet: HdPlanet) -> f64 {
        match planet {
            HdPlanet::Moon if jd_tt < 1721061.0 => 600.0,
            HdPlanet::Moon => 30.0,
            HdPlanet::Sun | HdPlanet::Mercury | HdPlanet::Venus => 10.0,
            _ => 10.0,
        }
    }

    #[test]
    fn matches_jpl_horizons_apparent_longitudes() {
        for &(jd, planet, expected) in HORIZONS {
            let actual = lng_of(&calc_planet_positions(jd), planet);
            let diff = angular_diff_arcsec(actual, expected);
            let tolerance = tolerance_arcsec(jd, planet);
            assert!(
                diff <= tolerance,
                "{planet:?} at JD {jd}: {actual:.7} vs Horizons {expected:.7} \
                 ({diff:.2}\" > {tolerance}\")"
            );
        }
    }

    #[test]
    fn earth_and_south_node_are_opposite() {
        let positions = calc_planet_positions(2451545.0);
        let sun = lng_of(&positions, HdPlanet::Sun);
        let earth = lng_of(&positions, HdPlanet::Earth);
        let nn = lng_of(&positions, HdPlanet::NorthNode);
        let sn = lng_of(&positions, HdPlanet::SouthNode);
        assert!(angular_diff_arcsec(earth, sun + 180.0) < 1e-9);
        assert!(angular_diff_arcsec(sn, nn + 180.0) < 1e-9);
    }

    #[test]
    fn ut_to_tt_adds_delta_t() {
        let jd_ut = 2451544.5; // 2000-01-01 00:00 UT
        let jd_tt = julian_day_tt(2000, 1, jd_ut);
        let delta_t = (jd_tt - jd_ut) * 86400.0;
        assert!((63.0..65.0).contains(&delta_t), "delta_t = {delta_t}");
    }

    #[test]
    fn true_node_differs_from_mean_node() {
        let jd_tt = 2451545.0;
        let jc = time::julian_cent(jd_tt);
        let mean = lunar::mn_ascend_node(jc).to_degrees();
        let actual = lng_of(&calc_planet_positions(jd_tt), HdPlanet::NorthNode);
        let diff = angular_diff_arcsec(actual, mean);
        assert!(diff > 60.0, "true and mean node differ by only {diff}\"");
    }

    #[test]
    fn jupiter_design_and_personality_close_in_7_bce() {
        // In 7 BCE Jupiter was looping retrograde during the Jupiter–Saturn
        // triple conjunction. The design moment (~30 Sep) falls on the
        // conjunction, so Jupiter's design and personality longitudes are
        // only ~0.62° apart (about two thirds of a line).
        let jd_ut = calc_julian_day(-6, 12, 25, 12, 0, 2.0);
        let jd_tt = julian_day_tt(-6, 12, jd_ut);
        let personality = calc_planet_positions(jd_tt);
        let design_tt = find_design_jd(jd_tt, lng_of(&personality, HdPlanet::Sun));
        let design = calc_planet_positions(design_tt);

        let personality_jupiter = lng_of(&personality, HdPlanet::Jupiter);
        let design_jupiter = lng_of(&design, HdPlanet::Jupiter);

        // JPL Horizons, Jupiter barycenter, DE441: 347.9672504 / 347.3487108
        assert!(angular_diff_arcsec(personality_jupiter, 347.9672504) < 30.0);
        assert!(angular_diff_arcsec(design_jupiter, 347.3487108) < 30.0);

        let separation = angular_diff_arcsec(personality_jupiter, design_jupiter) / 3600.0;
        assert!(
            (0.5..0.8).contains(&separation),
            "unexpected Jupiter separation: {separation}°"
        );
    }
}
