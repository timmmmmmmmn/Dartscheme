//! Live data via de (onofficiële) Sofascore-API.

use crate::model::{Match, Status};
use crate::schedule;
use serde_json::Value;
use std::time::Duration;

const BASE: &str = "https://api.sofascore.com/api/v1";
const UA: &str = "Mozilla/5.0 (Linux; Android 15; SM-S931B) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Mobile Safari/537.36";

pub fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(8))
        .user_agent(UA)
        .build()
}

fn get(a: &ureq::Agent, path: &str) -> Result<Value, String> {
    let r = a
        .get(&format!("{BASE}{path}"))
        .set("Accept", "application/json")
        .set("Referer", "https://www.sofascore.com/")
        .call();
    match r {
        Ok(r) => r.into_string().map_err(|e| e.to_string()).and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string())),
        Err(ureq::Error::Status(404, _)) => Ok(Value::Null),
        Err(e) => Err(e.to_string()),
    }
}

fn is_wc(ev: &Value) -> bool {
    let t = ev["tournament"]["uniqueTournament"]["name"]
        .as_str()
        .or(ev["tournament"]["name"].as_str())
        .unwrap_or("")
        .to_lowercase();
    let c = ev["tournament"]["category"]["name"].as_str().unwrap_or("").to_lowercase();
    t.contains("world championship") && !t.contains("women") && !t.contains("youth") && !t.contains("wdf")
        && (c.contains("pdc") || t.contains("pdc") || c.is_empty() || c.contains("darts"))
}

/// Zoek uniqueTournament-id en seizoen-id van het WK.
pub fn discover(a: &ureq::Agent, dates: &[String]) -> Result<Option<(i64, i64)>, String> {
    let mut last_err = None;
    for d in dates {
        match get(a, &format!("/sport/darts/scheduled-events/{d}")) {
            Ok(v) => {
                if let Some(evs) = v["events"].as_array() {
                    for ev in evs.iter().filter(|e| is_wc(e)) {
                        let ut = ev["tournament"]["uniqueTournament"]["id"].as_i64();
                        let se = ev["season"]["id"].as_i64();
                        if let (Some(u), Some(s)) = (ut, se) {
                            return Ok(Some((u, s)));
                        }
                    }
                }
            }
            Err(e) => last_err = Some(e),
        }
    }
    match last_err {
        Some(e) => Err(e),
        None => Ok(None),
    }
}

/// Alle wedstrijden van het seizoen (gespeeld + komend).
pub fn season_events(a: &ureq::Agent, ut: i64, season: i64) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    for dir in ["last", "next"] {
        for page in 0..8 {
            let v = get(a, &format!("/unique-tournament/{ut}/season/{season}/events/{dir}/{page}"))?;
            if let Some(evs) = v["events"].as_array() {
                out.extend(evs.iter().cloned());
            }
            if !v["hasNextPage"].as_bool().unwrap_or(false) {
                break;
            }
        }
    }
    Ok(out)
}

pub fn live_events(a: &ureq::Agent) -> Result<Vec<Value>, String> {
    let v = get(a, "/sport/darts/events/live")?;
    Ok(v["events"].as_array().map(|e| e.iter().filter(|x| is_wc(x)).cloned().collect()).unwrap_or_default())
}

fn round_of(ev: &Value) -> u8 {
    let ri = &ev["roundInfo"];
    let name = format!(
        "{} {}",
        ri["name"].as_str().unwrap_or(""),
        ri["slug"].as_str().unwrap_or("")
    )
    .to_lowercase();
    if name.contains("quarter") {
        5
    } else if name.contains("semi") {
        6
    } else if name.contains("final") {
        7
    } else if name.contains("1/64") {
        1
    } else if name.contains("1/32") {
        2
    } else if name.contains("1/16") {
        3
    } else if name.contains("1/8") {
        4
    } else if name.contains("128") {
        1
    } else if name.contains("64") {
        2
    } else if name.contains("32") {
        3
    } else if name.contains("16") {
        4
    } else {
        match ri["round"].as_i64() {
            Some(r @ 1..=7) => r as u8,
            _ => 0,
        }
    }
}

fn u(v: &Value) -> Option<u8> {
    v.as_i64().map(|x| x.clamp(0, 255) as u8)
}

fn legs(score: &Value) -> Option<u8> {
    let mut best: Option<(u32, u8)> = None;
    if let Some(o) = score.as_object() {
        for (k, v) in o {
            if let Some(n) = k.strip_prefix("period").and_then(|n| n.parse::<u32>().ok()) {
                if let Some(x) = u(v) {
                    if best.map_or(true, |(b, _)| n > b) {
                        best = Some((n, x));
                    }
                }
            }
        }
    }
    best.map(|b| b.1)
}

/// Verwerk Sofascore-events in de wedstrijdlijst.
pub fn merge(matches: &mut Vec<Match>, events: &[Value]) {
    for ev in events {
        let Some(id) = ev["id"].as_i64() else { continue };
        let p1 = ev["homeTeam"]["name"].as_str().unwrap_or("").to_string();
        let p2 = ev["awayTeam"]["name"].as_str().unwrap_or("").to_string();
        if p1.is_empty() || p2.is_empty() {
            continue;
        }
        let status = match ev["status"]["type"].as_str().unwrap_or("") {
            "inprogress" => Status::Live,
            "finished" => Status::Finished,
            _ => Status::Upcoming,
        };
        let start = ev["startTimestamp"].as_i64();
        let round = round_of(ev);

        let idx = matches.iter().position(|m| m.sofa_id == Some(id)).or_else(|| {
            matches.iter().position(|m| {
                ((crate::model::same_player(&m.p1, &p1) && crate::model::same_player(&m.p2, &p2))
                        || (crate::model::same_player(&m.p1, &p2) && crate::model::same_player(&m.p2, &p1)))
            })
        });
        let m = match idx {
            Some(i) => &mut matches[i],
            None => {
                let session = start.and_then(schedule::session_for).or(start).unwrap_or(0);
                matches.push(Match {
                    id: format!("s{id}"),
                    round,
                    session,
                    order: 0,
                    p1: p1.clone(),
                    p2: p2.clone(),
                    ..Default::default()
                });
                matches.last_mut().unwrap()
            }
        };
        // Zorg dat thuis/uit klopt met onze volgorde
        let swapped = crate::model::same_player(&m.p1, &p2) && !crate::model::same_player(&m.p1, &p1);
        let (hs, as_) = (&ev["homeScore"], &ev["awayScore"]);
        let (mut s1, mut s2) = (u(&hs["current"]).or(u(&hs["display"])), u(&as_["current"]).or(u(&as_["display"])));
        let (mut l1, mut l2) = (legs(hs), legs(as_));
        let mut w = ev["winnerCode"].as_i64().unwrap_or(0) as u8;
        if swapped {
            std::mem::swap(&mut s1, &mut s2);
            std::mem::swap(&mut l1, &mut l2);
            w = match w {
                1 => 2,
                2 => 1,
                x => x,
            };
        }
        m.sofa_id = Some(id);
        m.status = status;
        if status != Status::Upcoming {
            m.s1 = s1;
            m.s2 = s2;
        }
        if status == Status::Live {
            m.l1 = l1;
            m.l2 = l2;
        } else {
            m.l1 = None;
            m.l2 = None;
        }
        m.winner = if status == Status::Finished { w } else { 0 };
        if round != 0 && m.round == 0 {
            m.round = round;
        }
        if let Some(s) = start {
            m.start = Some(s);
            if m.order == 0 || m.session == 0 {
                if let Some(ses) = schedule::session_for(s) {
                    m.session = ses;
                } else if m.session == 0 {
                    m.session = s;
                }
            }
        }
    }
    // Volgorde binnen sessie voor nieuwe wedstrijden: op starttijd/id
    let mut sessions: Vec<i64> = matches.iter().filter(|m| m.order == 0).map(|m| m.session).collect();
    sessions.sort();
    sessions.dedup();
    for s in sessions {
        let mut idx: Vec<usize> = (0..matches.len()).filter(|&i| matches[i].session == s && matches[i].order == 0).collect();
        idx.sort_by_key(|&i| (matches[i].start.unwrap_or(0), matches[i].sofa_id.unwrap_or(0)));
        let base = matches.iter().filter(|m| m.session == s && m.order != 0).map(|m| m.order).max().unwrap_or(0);
        for (n, i) in idx.into_iter().enumerate() {
            matches[i].order = base + n as u8 + 1;
        }
    }
}

/// Statistieken van één wedstrijd: (naam, thuis, uit)
pub fn statistics(a: &ureq::Agent, id: i64) -> Result<Vec<(String, String, String)>, String> {
    let v = get(a, &format!("/event/{id}/statistics"))?;
    let mut out = Vec::new();
    let Some(periods) = v["statistics"].as_array() else { return Ok(out) };
    let p = periods.iter().find(|p| p["period"] == "ALL").or(periods.first());
    if let Some(p) = p {
        for g in p["groups"].as_array().into_iter().flatten() {
            for it in g["statisticsItems"].as_array().into_iter().flatten() {
                let s = |x: &Value| match x {
                    Value::String(s) => s.clone(),
                    Value::Null => "-".into(),
                    o => o.to_string(),
                };
                out.push((
                    translate(it["name"].as_str().unwrap_or("")),
                    s(&it["home"]),
                    s(&it["away"]),
                ));
            }
        }
    }
    Ok(out)
}

fn translate(n: &str) -> String {
    match n.to_lowercase().as_str() {
        "average 3 darts" | "average" => "Gemiddelde (3 pijlen)".into(),
        "thrown 180" | "180s" | "180" => "180's".into(),
        "thrown over 140" | "140+" => "140+".into(),
        "thrown over 100" | "100+" => "100+".into(),
        "highest checkout" => "Hoogste finish".into(),
        "checkouts over 100" => "Finishes 100+".into(),
        "checkouts accuracy" | "checkout %" => "Finish %".into(),
        _ => n.to_string(),
    }
}
