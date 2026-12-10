//! Landen van spelers en hoe hun vlag getekend wordt.

use crate::draw::COUNTRIES;
use crate::model::same_player;

pub fn code_of(name: &str) -> Option<&'static str> {
    COUNTRIES.iter().find(|(n, _)| same_player(n, name)).map(|(_, c)| *c)
}

/// Vlag-ontwerp: soort, kleurbanen, accentkleuren.
/// soort: 0 horizontale banen, 1 verticale banen, 2 kruis, 3 Scandinavisch kruis,
/// 4 Andreaskruis, 5 stip in midden, 6 driehoek links, 7 kanton linksboven
pub struct Flag {
    pub kind: i32,
    pub stripes: &'static [&'static str],
    pub a: &'static str,
    pub b: &'static str,
    pub name: &'static str,
}

const fn f(kind: i32, stripes: &'static [&'static str], a: &'static str, b: &'static str, name: &'static str) -> Flag {
    Flag { kind, stripes, a, b, name }
}

pub fn flag(code: &str) -> Flag {
    match code {
        "ENG" => f(2, &["#FFFFFF"], "#CE1124", "", "Engeland"),
        "SCO" => f(4, &["#005EB8"], "#FFFFFF", "", "Schotland"),
        "WAL" => f(5, &["#FFFFFF", "#00B140"], "#D30731", "", "Wales"),
        "NIR" => f(2, &["#FFFFFF"], "#CE1124", "", "Noord-Ierland"),
        "IRL" => f(1, &["#169B62", "#FFFFFF", "#FF883E"], "", "", "Ierland"),
        "NED" => f(0, &["#AE1C28", "#FFFFFF", "#21468B"], "", "", "Nederland"),
        "BEL" => f(1, &["#1A1A1A", "#FDDA24", "#EF3340"], "", "", "België"),
        "GER" => f(0, &["#1A1A1A", "#DD0000", "#FFCE00"], "", "", "Duitsland"),
        "AUT" => f(0, &["#ED2939", "#FFFFFF", "#ED2939"], "", "", "Oostenrijk"),
        "POL" => f(0, &["#FFFFFF", "#DC143C"], "", "", "Polen"),
        "CZE" => f(6, &["#FFFFFF", "#D7141A"], "#11457E", "", "Tsjechië"),
        "HUN" => f(0, &["#CE2939", "#FFFFFF", "#477050"], "", "", "Hongarije"),
        "LVA" => f(0, &["#9E3039", "#9E3039", "#FFFFFF", "#9E3039", "#9E3039"], "", "", "Letland"),
        "LTU" => f(0, &["#FDB913", "#006A44", "#C1272D"], "", "", "Litouwen"),
        "SWE" => f(3, &["#006AA7"], "#FECC00", "", "Zweden"),
        "NOR" => f(3, &["#BA0C2F"], "#FFFFFF", "#00205B", "Noorwegen"),
        "ESP" => f(0, &["#AA151B", "#F1BF00", "#F1BF00", "#AA151B"], "", "", "Spanje"),
        "POR" => f(1, &["#006600", "#006600", "#FF0000", "#FF0000", "#FF0000"], "", "", "Portugal"),
        "TUR" => f(5, &["#E30A17"], "#FFFFFF", "", "Turkije"),
        "JPN" => f(5, &["#FFFFFF"], "#BC002D", "", "Japan"),
        "CHN" => f(5, &["#DE2910"], "#FFDE00", "", "China"),
        "HKG" => f(5, &["#DE2910"], "#FFFFFF", "", "Hongkong"),
        "MAC" => f(5, &["#00785E"], "#FFFFFF", "", "Macau"),
        "PHI" => f(6, &["#0038A8", "#CE1126"], "#FFFFFF", "", "Filipijnen"),
        "IND" => f(5, &["#FF9933", "#FFFFFF", "#138808"], "#000080", "", "India"),
        "AUS" => f(7, &["#012169"], "#C8102E", "", "Australië"),
        "NZL" => f(7, &["#012169"], "#C8102E", "", "Nieuw-Zeeland"),
        "USA" => f(7, &["#B22234", "#FFFFFF", "#B22234", "#FFFFFF", "#B22234"], "#3C3B6E", "", "Verenigde Staten"),
        "CAN" => f(5, &["#D80621", "#FFFFFF", "#FFFFFF", "#D80621"], "#D80621", "v", "Canada"),
        "KEN" => f(0, &["#1A1A1A", "#BB0000", "#006600"], "", "", "Kenia"),
        "RSA" => f(6, &["#DE3831", "#007A4D", "#002395"], "#FFB612", "", "Zuid-Afrika"),
        "ARG" => f(5, &["#74ACDF", "#FFFFFF", "#74ACDF"], "#F6B40E", "", "Argentinië"),
        _ => f(0, &["#3A3A3C"], "", "", ""),
    }
}

/// De twee hoofdkleuren van een vlag (wit telt mee als er maar één kleur is).
pub fn main2(code: &str) -> [&'static str; 2] {
    let g = glow(code);
    if g.len() >= 2 {
        return [g[0], g[1]];
    }
    let fl = flag(code);
    let has_white = fl.stripes.contains(&"#FFFFFF") || fl.a == "#FFFFFF";
    let has_black = fl.stripes.contains(&"#1A1A1A");
    [g[0], if has_white { "#FFFFFF" } else if has_black { "#1A1A1A" } else { g[0] }]
}

/// Opvallende kleuren voor gradiënten (geen wit/zwart tenzij niets anders).
pub fn glow(code: &str) -> Vec<&'static str> {
    let fl = flag(code);
    let mut v: Vec<&'static str> = Vec::new();
    for c in fl.stripes.iter().copied().chain([fl.a, fl.b]) {
        if c.is_empty() || v.contains(&c) {
            continue;
        }
        let neutral = matches!(c, "#FFFFFF" | "#1A1A1A" | "#3A3A3C");
        if !neutral {
            v.push(c);
        }
    }
    if v.is_empty() {
        v.push("#3A3A3C");
    }
    v
}

/// Emoji-vlag voor widgets (Samsung toont deze netjes).
pub fn emoji(code: &str) -> String {
    let tag = |s: &str| -> String {
        let mut out = String::from('\u{1F3F4}');
        for c in s.chars() {
            out.push(char::from_u32(0xE0000 + c as u32).unwrap());
        }
        out.push('\u{E007F}');
        out
    };
    let iso = match code {
        "ENG" => return tag("gbeng"),
        "SCO" => return tag("gbsct"),
        "WAL" => return tag("gbwls"),
        "NIR" => "GB",
        "IRL" => "IE",
        "NED" => "NL",
        "BEL" => "BE",
        "GER" => "DE",
        "AUT" => "AT",
        "POL" => "PL",
        "CZE" => "CZ",
        "HUN" => "HU",
        "LVA" => "LV",
        "LTU" => "LT",
        "SWE" => "SE",
        "NOR" => "NO",
        "ESP" => "ES",
        "POR" => "PT",
        "TUR" => "TR",
        "JPN" => "JP",
        "CHN" => "CN",
        "HKG" => "HK",
        "MAC" => "MO",
        "PHI" => "PH",
        "IND" => "IN",
        "AUS" => "AU",
        "NZL" => "NZ",
        "USA" => "US",
        "CAN" => "CA",
        "KEN" => "KE",
        "RSA" => "ZA",
        "ARG" => "AR",
        _ => return String::new(),
    };
    iso.chars().map(|c| char::from_u32(0x1F1E6 + (c as u32 - 'A' as u32)).unwrap()).collect()
}
