//! Bracket op basis van de loting: wie speelt tegen wie, ronde voor ronde.

use crate::draw::SLOTS;
use crate::model::{same_player, Match, Status};

pub fn slot_of(name: &str) -> Option<usize> {
    SLOTS.iter().position(|(n, _)| same_player(n, name))
}

pub fn seed_of(name: &str) -> &'static str {
    slot_of(name).map(|i| SLOTS[i].1).unwrap_or("")
}

pub fn find<'a>(matches: &'a [Match], a: &str, b: &str) -> Option<&'a Match> {
    matches
        .iter()
        .find(|m| (same_player(&m.p1, a) && same_player(&m.p2, b)) || (same_player(&m.p1, b) && same_player(&m.p2, a)))
}

/// Winnaar van het blok `j` na ronde `r` (r = 0: de speler op die plek zelf).
pub fn winner(matches: &[Match], r: u32, j: usize) -> Option<String> {
    if r == 0 {
        return SLOTS.get(j).map(|s| s.0.to_string());
    }
    let a = winner(matches, r - 1, 2 * j)?;
    let b = winner(matches, r - 1, 2 * j + 1)?;
    let m = find(matches, &a, &b)?;
    if m.status != Status::Finished {
        return None;
    }
    let w = if m.winner == 1 { &m.p1 } else { &m.p2 };
    Some(if same_player(w, &a) { a } else { b })
}

/// Deelnemers aan wedstrijd `j` van ronde `r` (1..=7).
pub fn sides(matches: &[Match], r: u32, j: usize) -> (Option<String>, Option<String>) {
    (winner(matches, r - 1, 2 * j), winner(matches, r - 1, 2 * j + 1))
}

/// Omschrijving van een nog onbekende tegenstander.
pub fn pending_label(matches: &[Match], r: u32, j: usize) -> String {
    if r <= 1 {
        return SLOTS.get(j).map(|s| s.0.to_string()).unwrap_or_default();
    }
    match sides(matches, r - 1, j) {
        (Some(a), Some(b)) => format!("{} of {}", last(&a), last(&b)),
        _ => "Nog onbekend".into(),
    }
}

pub fn last(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().collect();
    // "van Gerwen", "de Graaf", ... houden
    let mut i = parts.len().saturating_sub(1);
    while i > 0 && matches!(parts[i - 1].to_lowercase().as_str(), "van" | "de" | "der" | "den" | "von") {
        i -= 1;
    }
    parts[i..].join(" ")
}

pub struct Step {
    pub round: u8,
    pub opponent: Option<String>,
    pub label: String,
    pub m: Option<Match>,
    /// 0 toekomst, 1 gewonnen, 2 verloren, 3 live, 4 volgende
    pub state: i32,
}

/// De weg van een speler door het toernooi.
pub fn path(matches: &[Match], name: &str) -> Vec<Step> {
    let Some(p) = slot_of(name) else { return vec![] };
    let mut out = Vec::new();
    let mut alive = true;
    let mut next_marked = false;
    for r in 1..=7u32 {
        let me_block = p >> (r - 1);
        let opp_block = me_block ^ 1;
        let in_round = winner(matches, r - 1, me_block).map_or(false, |w| same_player(&w, name));
        let opp = winner(matches, r - 1, opp_block);
        let m = opp.as_ref().and_then(|o| find(matches, name, o)).cloned();
        let state = match &m {
            Some(m) if in_round && m.status == Status::Finished => {
                let won = (m.winner == 1 && same_player(&m.p1, name)) || (m.winner == 2 && same_player(&m.p2, name));
                if won {
                    1
                } else {
                    alive = false;
                    2
                }
            }
            Some(m) if in_round && m.status == Status::Live => 3,
            _ => 0,
        };
        let state = if state == 0 && alive && !next_marked { 4 } else { state };
        if state == 4 || state == 3 {
            next_marked = true;
        }
        let label = match &opp {
            Some(o) => o.clone(),
            None => pending_label(matches, r, opp_block),
        };
        out.push(Step { round: r as u8, opponent: opp, label, m, state });
        if !alive {
            break;
        }
    }
    out
}
