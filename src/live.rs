//! Live standen tijdens een sessie.
//! - BBC Sport live blog (dagelijks een nieuwe pagina): sets en legs in de huidige set,
//!   in regels als "*Cullen 1-0 (2-1) Morris".
//! - Assendelft Media (de live-score-widget van Dartsnieuws.com): of een partij bezig is,
//!   gemiddelde, 180's, finishes en de geplande aanvangstijd per partij.

use crate::model::{best_of, fold, same_player, Match, Status};
use serde_json::Value;
use std::sync::Mutex;

const BROWSER_UA: &str = "Mozilla/5.0 (Linux; Android 14; SM-S931B) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Mobile Safari/537.36";
const ASSENDELFT: &str = "https://api.assendelftmedia.nl/api";

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub n1: String,
    pub n2: String,
    pub s: (u8, u8),
    pub l: Option<(u8, u8)>,
}

#[derive(Default)]
struct BbcCache {
    url: Option<String>,
    url_at: i64,
    lines: Vec<Line>,
    window: (i64, i64),
    at: i64,
}

static BBC: Mutex<Option<BbcCache>> = Mutex::new(None);

fn decode(s: &str) -> String {
    s.replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace('’', "'")
}

/// HTML → tekstregels (scripts en styles eruit).
pub fn text_lines(html: &str) -> Vec<String> {
    let mut out = String::with_capacity(html.len() / 4);
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let tag = &rest[i..];
        let low: String = tag.chars().take(8).collect::<String>().to_lowercase();
        let skip_to = if low.starts_with("<script") {
            tag.find("</script>").map(|e| e + 9)
        } else if low.starts_with("<style") {
            tag.find("</style>").map(|e| e + 8)
        } else {
            tag.find('>').map(|e| e + 1)
        };
        match skip_to {
            Some(e) => {
                out.push('\n');
                rest = &tag[e..];
            }
            None => {
                rest = "";
            }
        }
    }
    out.push_str(rest);
    decode(&out).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

fn valid_name(n: &str) -> bool {
    let n = n.trim();
    !n.is_empty()
        && n.len() <= 32
        && n.chars().next().map_or(false, |c| c.is_uppercase())
        && !n.chars().any(|c| c.is_ascii_digit() || matches!(c, ':' | ',' | '(' | ')' | '!' | '?'))
        && n.split_whitespace().count() <= 4
}

fn pair(s: &str) -> Option<(u8, u8, usize)> {
    // "3-1" of "3–1" aan het begin van s; geeft ook de lengte terug
    let b = s.char_indices().take_while(|(_, c)| c.is_ascii_digit()).last()?.0 + 1;
    let a: u8 = s[..b].parse().ok()?;
    let rest = &s[b..];
    let dash = rest.chars().next()?;
    if !matches!(dash, '-' | '–' | '—') {
        return None;
    }
    let rest2 = &rest[dash.len_utf8()..];
    let e = rest2.char_indices().take_while(|(_, c)| c.is_ascii_digit()).last()?.0 + 1;
    let c: u8 = rest2[..e].parse().ok()?;
    Some((a, c, b + dash.len_utf8() + e))
}

/// "*Cullen 1-0 (2-1) Morris", "LIVE: Joe Cullen 1-0 Tommy Morris", "Cullen 3-1 Morris*"
pub fn parse_line(raw: &str) -> Option<Line> {
    if raw.len() > 80 {
        return None;
    }
    let mut l = raw.trim();
    for p in ["LIVE:", "Live:", "FT:", "Result:"] {
        l = l.strip_prefix(p).unwrap_or(l).trim();
    }
    let l = l.trim_matches('*').trim();
    // eerste " cijfer" zoeken
    let idx = l.char_indices().find(|(i, c)| c.is_ascii_digit() && *i > 0 && l[..*i].ends_with(' '))?.0;
    let n1 = l[..idx].trim();
    let (a, b, len) = pair(&l[idx..])?;
    let mut rest = l[idx + len..].trim_start();
    let mut legs = None;
    if let Some(r) = rest.strip_prefix('(') {
        let (x, y, len) = pair(r)?;
        let r = r[len..].strip_prefix(')')?;
        legs = Some((x, y));
        rest = r.trim_start();
    }
    let n2 = rest.trim_end_matches('*').trim();
    if !valid_name(n1) || !valid_name(n2) || a > 7 || b > 7 {
        return None;
    }
    if !rest.starts_with(|c: char| c.is_uppercase()) {
        return None;
    }
    Some(Line { n1: n1.to_string(), n2: n2.to_string(), s: (a, b), l: legs })
}

/// Komt de naam uit de blog ("Cullen", "Van Gerwen", "R Smith", "Joe Cullen") overeen met de volledige naam?
pub fn name_match(short: &str, full: &str) -> bool {
    let s: Vec<String> = fold(short).split_whitespace().map(|x| x.to_string()).collect();
    let f: Vec<String> = fold(full).split_whitespace().map(|x| x.to_string()).collect();
    if s.is_empty() || f.is_empty() {
        return false;
    }
    if f.ends_with(&s) {
        return true;
    }
    if s.len() == 2 && s[0].len() == 1 {
        return f[0].starts_with(&s[0]) && f.last() == s.last();
    }
    same_player(short, full)
}

/// Hoe ver een stand is (om de nieuwste te kiezen). Een leg-stand met een 3 is een afgeronde set.
fn progress(x: &Line) -> (u8, u8) {
    let legs = match x.l {
        Some((a, b)) if a < 3 && b < 3 => a + b,
        _ => 0,
    };
    (x.s.0 + x.s.1, legs)
}

fn window_of(html: &str) -> (i64, i64) {
    let get = |k: &str| -> Option<i64> {
        let i = html.find(k)? + k.len();
        let rest = &html[i..];
        let rest = rest.trim_start_matches(['"', ':', ' ']);
        let end = rest.find('"')?;
        chrono::DateTime::parse_from_rfc3339(&rest[..end]).ok().map(|d| d.timestamp())
    };
    (get("\"coverageStartTime\"").unwrap_or(0), get("\"coverageEndTime\"").unwrap_or(0))
}

/// Alle standregels van de BBC-liveblog van vandaag (met tijdvenster van de blog).
fn bbc_lines(t: i64) -> Result<((i64, i64), Vec<Line>), String> {
    let mut guard = BBC.lock().unwrap_or_else(|e| e.into_inner());
    let c = guard.get_or_insert_with(BbcCache::default);
    if t - c.at < 50 && c.at > 0 {
        return Ok((c.window, c.lines.clone()));
    }
    let a = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(12))
        .user_agent(BROWSER_UA)
        .build();
    // Juiste blog van de dag vinden (hooguit eens per 20 min, of als de vorige verlopen is)
    let stale = c.url.is_none() || t - c.url_at > 1200 || (c.window.1 > 0 && t > c.window.1 + 3600);
    if stale {
        let idx = a.get("https://www.bbc.com/sport/darts").call().map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
        let mut ids: Vec<String> = Vec::new();
        let mut rest = idx.as_str();
        while let Some(i) = rest.find("/sport/darts/live/") {
            let tail = &rest[i + 18..];
            let id: String = tail.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            if !id.is_empty() && !ids.contains(&id) {
                ids.push(id);
            }
            rest = &tail[1..];
        }
        c.url = ids.first().map(|id| format!("https://www.bbc.com/sport/darts/live/{id}"));
        c.url_at = t;
    }
    let Some(url) = c.url.clone() else {
        c.at = t;
        c.lines.clear();
        return Ok(((0, 0), vec![]));
    };
    let html = a.get(&url).call().map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
    let window = window_of(&html);
    let lines: Vec<Line> = text_lines(&html).iter().filter_map(|l| parse_line(l)).collect();
    c.window = window;
    c.lines = lines.clone();
    c.at = t;
    Ok((window, lines))
}

/// Verwerk regels in de partijen. Alleen partijen uit sessies binnen het venster van de blog.
pub fn apply_bbc(matches: &mut [Match], window: (i64, i64), lines: &[Line]) -> usize {
    let mut n = 0;
    for m in matches.iter_mut() {
        if m.session == 0 || m.status == Status::Finished {
            continue;
        }
        if window.0 > 0 && (m.session < window.0 - 2 * 3600 || m.session > window.1 + 3600) {
            continue;
        }
        let best = lines
            .iter()
            .filter_map(|x| {
                if name_match(&x.n1, &m.p1) && name_match(&x.n2, &m.p2) {
                    Some(x.clone())
                } else if name_match(&x.n1, &m.p2) && name_match(&x.n2, &m.p1) {
                    Some(Line { n1: x.n2.clone(), n2: x.n1.clone(), s: (x.s.1, x.s.0), l: x.l.map(|(a, b)| (b, a)) })
                } else {
                    None
                }
            })
            .max_by_key(progress);
        let Some(x) = best else { continue };
        let need = best_of(m.round) / 2 + 1;
        if x.s.0 > need || x.s.1 > need {
            continue;
        }
        n += 1;
        m.s1 = Some(x.s.0);
        m.s2 = Some(x.s.1);
        if x.s.0 == need || x.s.1 == need {
            m.status = Status::Finished;
            m.winner = if x.s.0 > x.s.1 { 1 } else { 2 };
            m.l1 = None;
            m.l2 = None;
        } else {
            m.status = Status::Live;
            let (a, b) = match x.l {
                Some((a, b)) if a < 3 && b < 3 => (a, b),
                _ => (0, 0),
            };
            m.l1 = Some(a);
            m.l2 = Some(b);
        }
        if m.start.is_none() {
            m.start = Some(m.session);
        }
    }
    n
}

pub fn bbc(matches: &mut [Match], t: i64) -> Result<usize, String> {
    let (w, lines) = bbc_lines(t)?;
    Ok(apply_bbc(matches, w, &lines))
}

// ───────────── Assendelft (Dartsnieuws live scores) ─────────────

#[derive(Debug, Clone, Default)]
pub struct Game {
    pub p1: String,
    pub p2: String,
    pub status: i64,
    pub time: Option<i64>,
    pub avg: Option<(f64, f64)>,
    pub t180: Option<(u32, u32)>,
    pub co_pct: Option<(f64, f64)>,
    pub hi_co: Option<(u32, u32)>,
}

static EVENT: Mutex<Option<i64>> = Mutex::new(None);

fn event_id(a: &ureq::Agent) -> Result<i64, String> {
    if let Some(id) = *EVENT.lock().unwrap_or_else(|e| e.into_inner()) {
        return Ok(id);
    }
    let url = format!("{ASSENDELFT}/events?status%5B%5D=inprogress&status%5B%5D=scheduled&order_by=start_date&order_dir=asc");
    let v: Value = serde_json::from_str(&a.get(&url).call().map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let id = v["data"]
        .as_array()
        .and_then(|d| d.iter().find(|e| e["name"].as_str().map_or(false, |n| n.contains("World Championship"))))
        .and_then(|e| e["id"].as_i64())
        .ok_or("geen WK bij Assendelft")?;
    *EVENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(id);
    Ok(id)
}

pub fn parse_games(v: &Value) -> Vec<Game> {
    let list: Vec<&Value> = match v {
        Value::Array(a) => a.iter().collect(),
        Value::Object(o) => match o.get("data") {
            Some(Value::Array(a)) => a.iter().collect(),
            _ => o.values().collect(),
        },
        _ => vec![],
    };
    let mut out = Vec::new();
    for g in list {
        let Some(ps) = g["players"].as_array() else { continue };
        if ps.len() != 2 {
            continue;
        }
        let mut ps: Vec<&Value> = ps.iter().collect();
        ps.sort_by_key(|p| p["game_stats"]["order"].as_i64().unwrap_or(0));
        let name = |p: &Value| p["name"].as_str().unwrap_or("").trim().to_string();
        let st = |p: &Value, k: &str| p["game_stats"]["stats"][k].as_f64();
        let both = |k: &str| match (st(ps[0], k), st(ps[1], k)) {
            (Some(a), Some(b)) => Some((a, b)),
            _ => None,
        };
        out.push(Game {
            p1: name(ps[0]),
            p2: name(ps[1]),
            status: g["status"].as_i64().unwrap_or(0),
            time: g["game_time"].as_str().and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()).map(|d| d.timestamp()),
            avg: both("three_dart_average"),
            t180: both("180_plus_thrown").map(|(a, b)| (a as u32, b as u32)),
            co_pct: both("checkout_percentage"),
            hi_co: both("highest_checkout").map(|(a, b)| (a as u32, b as u32)),
        });
    }
    out
}

pub fn games(a: &ureq::Agent) -> Result<Vec<Game>, String> {
    let id = event_id(a)?;
    let body = a.get(&format!("{ASSENDELFT}/games?event_id={id}")).call().map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(parse_games(&v))
}

/// Verwerk: geplande tijd, live-status en statistieken.
pub fn apply_games(matches: &mut [Match], games: &[Game]) {
    for g in games {
        let Some(m) = matches.iter_mut().find(|m| m.has(&g.p1) && m.has(&g.p2)) else { continue };
        let swap = same_player(&m.p1, &g.p2) && !same_player(&m.p1, &g.p1);
        let sw = |x: (f64, f64)| if swap { (x.1, x.0) } else { x };
        let swu = |x: (u32, u32)| if swap { (x.1, x.0) } else { x };
        m.eta = g.time;
        if g.status != 0 {
            if let Some((a, b)) = g.avg.map(sw) {
                if a + b > 0.0 && (m.status == Status::Live || m.avg1.is_none()) {
                    m.avg1 = Some(format!("{a:.2}"));
                    m.avg2 = Some(format!("{b:.2}"));
                }
            }
            m.t180 = g.t180.map(swu);
            m.co = g.co_pct.map(sw).map(|(a, b)| (format!("{a:.0}%"), format!("{b:.0}%")));
            m.hi_co = g.hi_co.map(swu);
        }
        if g.status == 3 && m.status == Status::Upcoming {
            m.status = Status::Live;
            m.s1 = Some(m.s1.unwrap_or(0));
            m.s2 = Some(m.s2.unwrap_or(0));
            if m.start.is_none() {
                m.start = Some(g.time.unwrap_or(m.session));
            }
        }
    }
}
