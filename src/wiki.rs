//! Uitslagen en speelschema uit het Wikipedia-artikel (open data, CC BY-SA).
//! De schematabellen per dag bevatten sessie, volgorde, spelers, gemiddelden en sets.

use crate::model::{best_of, same_player, Match, Status};
use chrono::{TimeZone, Utc};
use serde_json::Value;

const PAGES: &[&str] = &["2027_PDC_World_Darts_Championship", "Draft:2027_PDC_World_Darts_Championship"];

#[derive(Debug, Clone)]
pub struct Row {
    pub round: u8,
    pub session: i64,
    pub order: u8,
    pub p1: String,
    pub p2: String,
    pub s1: Option<u8>,
    pub s2: Option<u8>,
    pub avg1: Option<String>,
    pub avg2: Option<String>,
    pub sets: Vec<(u8, u8)>,
    pub bold: u8,
}

pub fn fetch(a: &ureq::Agent) -> Result<Vec<Row>, String> {
    let mut err = String::from("geen artikel");
    for p in PAGES {
        let url = format!(
            "https://en.wikipedia.org/w/api.php?action=parse&page={p}&prop=wikitext&format=json&formatversion=2&redirects=1"
        );
        match a.get(&url).call() {
            Ok(r) => {
                let body = r.into_string().map_err(|e| e.to_string())?;
                let v: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
                if let Some(w) = v["parse"]["wikitext"].as_str() {
                    return Ok(parse(w));
                }
                err = v["error"]["code"].as_str().unwrap_or("onbekend").to_string();
            }
            Err(e) => err = e.to_string(),
        }
    }
    Err(err)
}

fn month(s: &str) -> Option<u32> {
    let m = s.to_lowercase();
    if m.starts_with("dec") {
        Some(12)
    } else if m.starts_with("jan") {
        Some(1)
    } else {
        None
    }
}

/// "Saturday, 20 December" → (maand, dag)
fn date_in(line: &str) -> Option<(u32, u32)> {
    let i = line.find("title=")?;
    let rest = &line[i + 6..];
    let rest = rest.split(['}', '|']).next()?;
    let mut day = None;
    for tok in rest.split(|c: char| !c.is_alphanumeric()) {
        if let Ok(d) = tok.parse::<u32>() {
            if (1..=31).contains(&d) {
                day = Some(d);
            }
        } else if let (Some(d), Some(m)) = (day, month(tok)) {
            return Some((m, d));
        }
    }
    None
}

fn time_in(line: &str) -> Option<(u32, u32)> {
    let b = line.as_bytes();
    for i in 0..b.len().saturating_sub(4) {
        if b[i].is_ascii_digit() && b[i + 1].is_ascii_digit() && b[i + 2] == b':' && b[i + 3].is_ascii_digit() && b[i + 4].is_ascii_digit() {
            let h = line[i..i + 2].parse().ok()?;
            let m = line[i + 3..i + 5].parse().ok()?;
            return Some((h, m));
        }
    }
    None
}

fn strip_templates(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '{' && chars.peek() == Some(&'{') {
            chars.next();
            depth += 1;
        } else if c == '}' && chars.peek() == Some(&'}') && depth > 0 {
            chars.next();
            depth -= 1;
        } else if depth == 0 {
            out.push(c);
        }
    }
    out
}

fn player(cell: &str) -> (String, Option<String>, bool) {
    let bold = cell.contains("'''");
    let c = strip_templates(&cell.replace("'''", ""));
    let c = c.split("<ref").next().unwrap_or("").to_string();
    let (name, rest) = if let Some(i) = c.find("[[") {
        let after = &c[i + 2..];
        let end = after.find("]]").unwrap_or(after.len());
        let inner = &after[..end];
        let name = inner.rsplit('|').next().unwrap_or(inner).trim().to_string();
        (name, after[(end + 2).min(after.len())..].to_string())
    } else {
        let t = c.trim();
        let (n, avg) = match t.rsplit_once(' ') {
            Some((n, a)) if a.parse::<f32>().is_ok() => (n.to_string(), a.to_string()),
            _ => (t.to_string(), String::new()),
        };
        (n, avg)
    };
    let avg = rest
        .split_whitespace()
        .find(|t| t.contains('.') && t.parse::<f32>().is_ok())
        .map(|s| s.to_string());
    (name.trim().to_string(), avg, bold)
}

fn dart_score(cell: &str) -> Option<(u8, u8)> {
    let Some(i) = cell.find("dart score|") else {
        // platte tekst zoals "3–1"
        let c = strip_templates(cell).replace("'''", "");
        let parts: Vec<&str> = c.split(['–', '-', '—', ':']).map(|x| x.trim()).collect();
        if parts.len() == 2 {
            if let (Ok(a), Ok(b)) = (parts[0].parse::<u8>(), parts[1].parse::<u8>()) {
                return Some((a, b));
            }
        }
        return None;
    };
    let rest = &cell[i + 11..];
    let rest = rest.split("}}").next()?;
    let mut it = rest.split('|').map(|x| x.trim().parse::<u8>());
    match (it.next(), it.next()) {
        (Some(Ok(a)), Some(Ok(b))) => Some((a, b)),
        _ => None,
    }
}

fn round_of(cell: &str) -> Option<u8> {
    let c = cell.rsplit('|').next().unwrap_or(cell).trim().replace("'''", "");
    let c = c.trim().to_uppercase();
    match c.as_str() {
        "1" | "2" | "3" | "4" => c.parse().ok(),
        "QF" | "KF" => Some(5),
        "SF" => Some(6),
        "F" | "FINAL" => Some(7),
        _ => None,
    }
}

pub fn parse(w: &str) -> Vec<Row> {
    let mut out = Vec::new();
    let mut date: Option<(u32, u32)> = None;
    let mut session: Option<i64> = None;
    let mut round = 0u8;
    let mut order = 0u8;
    for raw in w.lines() {
        let line = raw.trim();
        if line.contains("title=") {
            if let Some(d) = date_in(line) {
                date = Some(d);
            }
            continue;
        }
        if line.starts_with("|+") || (line.starts_with('!') && line.to_lowercase().contains("session")) {
            if let (Some((m, d)), Some((h, mi))) = (date, time_in(line)) {
                let y = if m == 1 { 2027 } else { 2026 };
                session = Utc.with_ymd_and_hms(y, m, d, h, mi, 0).single().map(|t| t.timestamp());
                order = 0;
            }
            continue;
        }
        if !line.starts_with('|') || line.starts_with("|-") || line.starts_with("|}") || !line.contains("||") {
            continue;
        }
        let Some(ses) = session else { continue };
        let cells: Vec<&str> = line[1..].split("||").map(|c| c.trim()).collect();
        if cells.len() < 4 || cells[0].replace("'''", "").trim().parse::<u32>().is_err() {
            continue;
        }
        let mut i = 1;
        if let Some(r) = round_of(cells[1]) {
            if cells[1].contains("rowspan") || cells.len() >= 5 && !cells[1].contains("[[") {
                round = r;
                i = 2;
            }
        }
        if cells.len() < i + 3 || round == 0 {
            continue;
        }
        let (p1, avg1, b1) = player(cells[i]);
        let (p2, avg2, b2) = player(cells[i + 2]);
        if p1.is_empty() || p2.is_empty() {
            continue;
        }
        let sc = dart_score(cells[i + 1]);
        let sets: Vec<(u8, u8)> = cells[i + 3..].iter().filter_map(|c| dart_score(c)).collect();
        order += 1;
        out.push(Row {
            round,
            session: ses,
            order,
            p1,
            p2,
            s1: sc.map(|s| s.0),
            s2: sc.map(|s| s.1),
            avg1,
            avg2,
            sets,
            bold: if b1 { 1 } else if b2 { 2 } else { 0 },
        });
    }
    out
}

/// Verwerk de rijen in de wedstrijdlijst.
pub fn merge(matches: &mut Vec<Match>, rows: &[Row]) {
    for r in rows {
        let idx = matches.iter().position(|m| {
            (same_player(&m.p1, &r.p1) && same_player(&m.p2, &r.p2)) || (same_player(&m.p1, &r.p2) && same_player(&m.p2, &r.p1))
        });
        let m = match idx {
            Some(i) => &mut matches[i],
            None => {
                matches.push(Match {
                    id: format!("w{}-{}", r.round, crate::model::pair_key(&r.p1, &r.p2)),
                    p1: r.p1.clone(),
                    p2: r.p2.clone(),
                    ..Default::default()
                });
                matches.last_mut().unwrap()
            }
        };
        let swap = same_player(&m.p1, &r.p2) && !same_player(&m.p1, &r.p1);
        let (mut s1, mut s2, mut a1, mut a2, mut bold) = (r.s1, r.s2, r.avg1.clone(), r.avg2.clone(), r.bold);
        let mut sets = r.sets.clone();
        if swap {
            std::mem::swap(&mut s1, &mut s2);
            std::mem::swap(&mut a1, &mut a2);
            sets = sets.into_iter().map(|(a, b)| (b, a)).collect();
            bold = match bold {
                1 => 2,
                2 => 1,
                x => x,
            };
        }
        m.round = r.round;
        m.session = r.session;
        m.order = r.order;
        let need = best_of(r.round) / 2 + 1;
        let (x, y) = (s1.unwrap_or(0), s2.unwrap_or(0));
        let done = x >= need || y >= need;
        if m.status == Status::Finished && !done {
            // Uitslag kwam al binnen via de liveblog; Wikipedia loopt nog achter
            if m.avg1.is_none() {
                m.avg1 = a1;
                m.avg2 = a2;
            }
            continue;
        }
        let started = x + y > 0 || !sets.is_empty();
        m.avg1 = a1;
        m.avg2 = a2;
        m.status = if done {
            Status::Finished
        } else if started {
            Status::Live
        } else {
            Status::Upcoming
        };
        if m.status != Status::Upcoming {
            m.s1 = Some(x);
            m.s2 = Some(y);
        } else {
            m.s1 = None;
            m.s2 = None;
        }
        m.winner = if done {
            if x > y { 1 } else { 2 }
        } else if bold > 0 && started && false {
            bold
        } else {
            0
        };
        if m.status == Status::Live {
            let cur = sets.get((x + y) as usize).copied();
            m.l1 = cur.map(|c| c.0);
            m.l2 = cur.map(|c| c.1);
        } else {
            m.l1 = None;
            m.l2 = None;
        }
        m.sets = sets;
        if m.start.is_none() && m.status != Status::Upcoming {
            m.start = Some(m.session);
        }
    }
}
