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
                    let mut rows = parse(w);
                    rows.extend(parse_bracket(w));
                    return Ok(rows);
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

/// Speler uit een sjabloon zoals {{PDCFlag|Naam|avg=98.67|b=1}} of {{flagathlete|[[Link|Naam]]|NED}}
fn player_tpl(cell: &str) -> Option<(String, Option<String>, bool)> {
    let i = cell.find("{{")?;
    let rest = &cell[i + 2..];
    let inner = &rest[..rest.find("}}")?];
    let (kind, args) = inner.split_once('|')?;
    let kind = kind.trim().to_lowercase();
    if !kind.contains("flag") {
        return None;
    }
    // Splits op '|' buiten [[...]]
    let mut toks = Vec::new();
    let mut buf = String::new();
    let mut depth = 0i32;
    for c in args.chars() {
        match c {
            '[' => { depth += 1; buf.push(c); }
            ']' => { depth -= 1; buf.push(c); }
            '|' if depth <= 0 => toks.push(std::mem::take(&mut buf)),
            _ => buf.push(c),
        }
    }
    toks.push(buf);
    let (mut name, mut avg, mut bold) = (String::new(), None, cell.contains("'''"));
    for t in &toks {
        let t = t.trim();
        if let Some(v) = t.strip_prefix("avg=") {
            let v = v.trim();
            if v.parse::<f32>().is_ok() {
                avg = Some(v.to_string());
            }
        } else if let Some(v) = t.strip_prefix("b=") {
            bold |= v.trim() == "1";
        } else if name.is_empty() && !t.is_empty() && !t.contains('=') {
            let n = t.trim_start_matches("[[").trim_end_matches("]]");
            name = n.rsplit('|').next().unwrap_or(n).trim().to_string();
        }
    }
    (!name.is_empty()).then_some((name, avg, bold))
}

fn player(cell: &str) -> (String, Option<String>, bool) {
    if let Some(p) = player_tpl(cell) {
        return p;
    }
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

/// Splits een tabelrij op "||", maar niet binnen {{...}} of [[...]]
fn split_cells(line: &str) -> Vec<&str> {
    let b = line.as_bytes();
    let (mut out, mut start, mut depth, mut i) = (Vec::new(), 0, 0i32, 0);
    while i < b.len() {
        match b[i] {
            b'{' | b'[' if b.get(i + 1) == Some(&b[i]) => { depth += 1; i += 2; continue; }
            b'}' | b']' if b.get(i + 1) == Some(&b[i]) => { depth -= 1; i += 2; continue; }
            b'|' if depth <= 0 && b.get(i + 1) == Some(&b'|') => {
                out.push(line[start..i].trim());
                i += 2;
                start = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(line[start..].trim());
    out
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
        let cells: Vec<&str> = split_cells(&line[1..]);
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

/// Uitslagen uit het speelschema (de "Draw"-sectie). Die wordt vaak eerder bijgewerkt dan
/// de schematabellen. Rijen hebben session = 0 en vullen alleen uitslagen aan.
pub fn parse_bracket(w: &str) -> Vec<Row> {
    use std::collections::BTreeMap;
    let mut out = Vec::new();
    let mut offset = 0u8;
    let mut block: BTreeMap<(u8, u8), (String, Option<String>, Option<u8>)> = BTreeMap::new();
    let flush = |block: &mut BTreeMap<(u8, u8), (String, Option<String>, Option<u8>)>, offset: u8, out: &mut Vec<Row>| {
        for (&(rd, n), a) in block.iter() {
            if n % 2 == 0 {
                continue;
            }
            let Some(b) = block.get(&(rd, n + 1)) else { continue };
            if a.0.is_empty() || b.0.is_empty() {
                continue;
            }
            let round = rd + offset;
            out.push(Row {
                round,
                session: 0,
                order: 0,
                p1: a.0.clone(),
                p2: b.0.clone(),
                s1: a.2,
                s2: b.2,
                avg1: a.1.clone(),
                avg2: b.1.clone(),
                sets: Vec::new(),
                bold: 0,
            });
        }
        block.clear();
    };
    for raw in w.lines() {
        let line = raw.trim();
        if line.starts_with("==") {
            flush(&mut block, offset, &mut out);
            let h = line.trim_matches('=').trim().to_lowercase();
            if h.starts_with("final") {
                offset = 4;
            } else if h.starts_with("section") || h.contains("quarter") {
                offset = 0;
            }
            continue;
        }
        let Some(rest) = line.strip_prefix("| RD").or_else(|| line.strip_prefix("|RD")) else { continue };
        let Some((key, val)) = rest.split_once('=') else { continue };
        let key = key.trim();
        let Some((rd, field)) = key.split_once('-') else { continue };
        let Ok(rd) = rd.parse::<u8>() else { continue };
        let (kind, num) = field.split_at(field.find(|c: char| c.is_ascii_digit()).unwrap_or(field.len()));
        let Ok(n) = num.parse::<u8>() else { continue };
        let e = block.entry((rd, n)).or_insert((String::new(), None, None));
        match kind {
            "team" => {
                if let Some((name, avg, _)) = player_tpl(val) {
                    e.0 = name;
                    e.1 = avg;
                }
            }
            "score" => e.2 = strip_templates(val).replace("'''", "").trim().parse().ok(),
            _ => {}
        }
    }
    flush(&mut block, offset, &mut out);
    out
}

/// Verwerk de rijen in de wedstrijdlijst.
pub fn merge(matches: &mut Vec<Match>, rows: &[Row]) {
    for r in rows {
        let idx = matches.iter().position(|m| {
            (same_player(&m.p1, &r.p1) && same_player(&m.p2, &r.p2)) || (same_player(&m.p1, &r.p2) && same_player(&m.p2, &r.p1))
        });
        if r.session == 0 {
            // Uitslag uit het speelschema: alleen een bestaande, nog niet afgeronde partij aanvullen
            if let Some(i) = idx {
                apply_result(&mut matches[i], r);
            }
            continue;
        }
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
        // Geen live-standen: alleen gespeeld of nog te spelen
        let _ = bold;
        m.avg1 = if done { a1 } else { None };
        m.avg2 = if done { a2 } else { None };
        m.status = if done { Status::Finished } else { Status::Upcoming };
        m.s1 = if done { Some(x) } else { None };
        m.s2 = if done { Some(y) } else { None };
        m.winner = if done { if x > y { 1 } else { 2 } } else { 0 };
        m.l1 = None;
        m.l2 = None;
        m.sets = if done { sets } else { Vec::new() };
        if m.start.is_none() && done {
            m.start = Some(m.session);
        }
    }
}

fn apply_result(m: &mut Match, r: &Row) {
    if m.status == Status::Finished || m.round != r.round {
        return;
    }
    let swap = same_player(&m.p1, &r.p2) && !same_player(&m.p1, &r.p1);
    let (mut x, mut y, mut a1, mut a2) = (r.s1.unwrap_or(0), r.s2.unwrap_or(0), r.avg1.clone(), r.avg2.clone());
    if swap {
        std::mem::swap(&mut x, &mut y);
        std::mem::swap(&mut a1, &mut a2);
    }
    let need = best_of(r.round) / 2 + 1;
    if x < need && y < need {
        return;
    }
    m.status = Status::Finished;
    m.s1 = Some(x);
    m.s2 = Some(y);
    m.winner = if x > y { 1 } else { 2 };
    m.avg1 = a1;
    m.avg2 = a2;
    if m.start.is_none() {
        m.start = Some(m.session);
    }
}
