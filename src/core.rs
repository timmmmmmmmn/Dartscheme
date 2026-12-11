//! Opslag, verversen en meldingslogica (gedeeld door app en achtergrond-alarm).

use crate::model::{pair_key, round_name, same_player, Match, NewsItem, Status};
use crate::schedule;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub static LOCK: Mutex<()> = Mutex::new(());

fn d_true() -> bool {
    true
}
fn d_lead() -> u32 {
    15
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Store {
    #[serde(default)]
    pub players: Vec<String>,
    #[serde(default)]
    pub matches: Vec<String>,
    #[serde(default = "d_lead")]
    pub lead: u32,
    #[serde(default = "d_true")]
    pub notify_live: bool,
    #[serde(default)]
    pub notify_sets: bool,
    #[serde(default)]
    pub notify_all_results: bool,
    #[serde(default)]
    pub ids: Option<(i64, i64)>,
    #[serde(default = "d_true")]
    pub auto_update: bool,
    #[serde(default)]
    pub update_checked: i64,
    #[serde(default)]
    pub states: HashMap<String, (Status, u8, u8)>,
    #[serde(default)]
    pub reminded: Vec<String>,
    /// Live stand als Live Update (Android 16 / Samsung Now Bar)
    #[serde(default = "d_true")]
    pub now_bar: bool,
}

impl Default for Store {
    fn default() -> Self {
        serde_json::from_str("{}").unwrap()
    }
}

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Cache {
    pub matches: Vec<Match>,
    #[serde(default)]
    pub news: Vec<NewsItem>,
    #[serde(default)]
    pub updated: i64,
    #[serde(default)]
    pub news_updated: i64,
}

fn path(dir: &Path, f: &str) -> PathBuf {
    dir.join(f)
}

fn read<T: for<'a> Deserialize<'a> + Default>(p: PathBuf) -> T {
    std::fs::read(&p)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn write<T: Serialize>(p: PathBuf, v: &T) {
    if let Ok(b) = serde_json::to_vec(v) {
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, b).is_ok() {
            let _ = std::fs::rename(tmp, p);
        }
    }
}

pub fn load_store(dir: &Path) -> Store {
    read(path(dir, "store.json"))
}
pub fn save_store(dir: &Path, s: &Store) {
    write(path(dir, "store.json"), s)
}
pub fn load_cache(dir: &Path) -> Cache {
    let mut c: Cache = read(path(dir, "cache.json"));
    if c.matches.is_empty() {
        c.matches = schedule::first_round();
    }
    c
}
pub fn save_cache(dir: &Path, c: &Cache) {
    write(path(dir, "cache.json"), c)
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Haal uitslagen/schema op (Wikipedia) en live standen (BBC-liveblog en de live-score-dienst
/// achter Dartsnieuws.com), en verwerk alles in de cache.
pub fn refresh(dir: &Path, _store: &mut Store, cache: &mut Cache, _full: bool) -> Result<(), String> {
    let a = crate::http::agent();
    let t = now();
    let wiki = crate::wiki::fetch(&a);
    if let Ok(rows) = &wiki {
        crate::wiki::merge(&mut cache.matches, rows);
    }
    let games = crate::live::games(&a);
    if let Ok(g) = &games {
        crate::live::apply_games(&mut cache.matches, g);
    }
    let in_session = schedule::sessions().iter().any(|s| t >= s.start - 1800 && t < s.start + 7 * 3600);
    let bbc = if in_session || cache.matches.iter().any(|m| m.status == Status::Live) {
        crate::live::bbc(&mut cache.matches, t)
    } else {
        Ok(0)
    };
    if let Err(e) = &games {
        log::warn!("live-scores: {e}");
    }
    if let Err(e) = &bbc {
        log::warn!("bbc: {e}");
    }
    // Zonder live-bron: schatten welke partij bezig is
    if games.is_err() && !matches!(bbc, Ok(n) if n > 0) {
        infer_live(&mut cache.matches, t);
    }
    if wiki.is_err() && games.is_err() && bbc.is_err() {
        return Err(wiki.err().unwrap_or_default());
    }
    cache.updated = t;
    save_cache(dir, cache);
    Ok(())
}

/// Wikipedia loopt achter: in een lopende sessie is de eerste niet-afgeronde partij
/// (op volgorde) vrijwel zeker bezig. Die markeren we als live.
pub fn infer_live(matches: &mut [Match], t: i64) {
    let mut sessions: Vec<i64> = matches.iter().map(|m| m.session).filter(|s| *s > 0 && *s <= t && t < s + 7 * 3600).collect();
    sessions.sort();
    sessions.dedup();
    for s in sessions {
        if matches.iter().any(|m| m.session == s && m.status == Status::Live) {
            continue;
        }
        let idx = matches
            .iter()
            .enumerate()
            .filter(|(_, m)| m.session == s && m.status == Status::Upcoming)
            .min_by_key(|(_, m)| m.order)
            .map(|(i, _)| i);
        // alleen als alle eerdere partijen in die sessie klaar zijn
        if let Some(i) = idx {
            let ord = matches[i].order;
            let earlier_done = matches.iter().filter(|m| m.session == s && m.order < ord).all(|m| m.status == Status::Finished);
            if earlier_done {
                let m = &mut matches[i];
                m.status = Status::Live;
                m.s1 = Some(m.s1.unwrap_or(0));
                m.s2 = Some(m.s2.unwrap_or(0));
                if m.start.is_none() {
                    m.start = Some(t);
                }
            }
        }
    }
}

pub fn refresh_news(cache: &mut Cache) -> Result<(), String> {
    let a = crate::http::agent();
    cache.news = crate::news::fetch(&a)?;
    cache.news_updated = now();
    Ok(())
}

pub fn is_followed(store: &Store, m: &Match) -> bool {
    store.matches.contains(&m.key()) || store.players.iter().any(|p| m.has(p))
}

pub fn player_followed(store: &Store, name: &str) -> bool {
    store.players.iter().any(|p| same_player(p, name))
}

/// Is speler nog in het toernooi?
pub fn alive(matches: &[Match], name: &str) -> bool {
    !matches.iter().any(|m| {
        m.status == Status::Finished
            && ((m.winner == 2 && same_player(&m.p1, name)) || (m.winner == 1 && same_player(&m.p2, name)))
    })
}

fn nid(s: &str) -> i32 {
    let mut h: u32 = 2166136261;
    for b in s.bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    (h & 0x7fff_ffff) as i32
}

pub struct Note {
    pub id: i32,
    pub title: String,
    pub body: String,
    pub live: bool,
    /// knop "Kijk op Viaplay" tonen
    pub watch: bool,
    /// Doorlopende live-stand (Now Bar): korte tekst voor de statusbalk
    pub ongoing: Option<String>,
    /// Melding met dit id weghalen
    pub cancel: bool,
}

pub const NOW_ID: i32 = 4242;

fn note(id: i32, title: String, body: String, live: bool, watch: bool) -> Note {
    Note { id, title, body, live, watch, ongoing: None, cancel: false }
}

pub fn score(m: &Match) -> String {
    format!("{} {} – {} {}", m.p1, m.s1.unwrap_or(0), m.s2.unwrap_or(0), m.p2)
}

/// Achtergrondcontrole. Geeft (seconden tot volgende controle, 0 = stoppen) en meldingen.
pub fn check(dir: &Path, widgets: bool) -> (i64, Vec<Note>) {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut store = load_store(dir);
    let mut cache = load_cache(dir);
    let notify = !store.players.is_empty() || !store.matches.is_empty() || store.notify_all_results;
    let display = widgets || store.now_bar;
    if !notify && !display {
        let mut off = note(NOW_ID, String::new(), String::new(), true, false);
        off.cancel = true;
        return (0, vec![off]);
    }
    // Net ververst door de app? Dan niet opnieuw ophalen.
    let fetched = if now() - cache.updated < 45 { true } else { refresh(dir, &mut store, &mut cache, true).is_ok() };
    let t = now();
    let mut notes = Vec::new();

    for m in &cache.matches {
        let followed = is_followed(&store, m);
        if !followed && !store.notify_all_results {
            continue;
        }
        let key = m.key();
        let est = m.estimate();
        // Herinnering vooraf
        if followed && m.status == Status::Upcoming && !store.reminded.contains(&key) {
            let at = est - store.lead as i64 * 60;
            if t >= at && t < est + 3600 {
                let mins = ((est - t).max(0) + 59) / 60;
                notes.push(note(nid(&format!("r{key}")), format!("🎯 {} – {}", m.p1, m.p2), if mins > 0 {
                        format!("{} · verwacht over ± {} min ({})", round_name(m.round), mins, crate::fmt_time(est))
                    } else {
                        format!("{} · kan elk moment beginnen", round_name(m.round))
                    }, false, true));
                store.reminded.push(key.clone());
            }
        }
        if !fetched {
            continue;
        }
        let now_state = (m.status, m.s1.unwrap_or(0), m.s2.unwrap_or(0));
        let prev = store.states.get(&key).copied();
        if prev == Some(now_state) {
            continue;
        }
        let prev_status = prev.map(|p| p.0).unwrap_or(Status::Upcoming);
        if store.notify_live || !followed {
            match m.status {
                Status::Live if followed && prev_status == Status::Upcoming => notes.push(note(nid(&format!("l{key}")), format!("🔴 Begonnen: {} – {}", m.p1, m.p2), format!("{} · eerste tot {} sets", round_name(m.round), crate::model::best_of(m.round) / 2 + 1), true, true)),
                Status::Live if followed && store.notify_sets && prev.is_some() => notes.push(note(nid(&format!("l{key}")), "Setstand".into(), score(m), true, true)),
                Status::Finished if prev_status != Status::Finished && prev.is_some() || (prev.is_none() && followed && m.start.map_or(false, |s| t - s < 6 * 3600)) => {
                    let w = match m.winner {
                        1 => format!("{} wint", m.p1),
                        2 => format!("{} wint", m.p2),
                        _ => "Afgelopen".into(),
                    };
                    notes.push(note(nid(&format!("l{key}")), format!("🏁 {w}"), format!("{} · {}", score(m), round_name(m.round)), true, false))
                }
                _ => {}
            }
        }
        store.states.insert(key, now_state);
    }

    // Volgende controle bepalen
    let mut next: Option<i64> = None;
    let mut cand = |x: i64| {
        let x = x.max(t + 60);
        next = Some(next.map_or(x, |n| n.min(x)));
    };
    // Widgets en Now Bar: vaak tijdens live partijen, rustig in een sessie, anders tot de volgende sessie
    if display {
        let live = cache.matches.iter().any(|m| m.status == Status::Live);
        let active = schedule::sessions().iter().any(|s| t >= s.start - 900 && t < s.start + 7 * 3600)
            && cache.matches.iter().any(|m| m.status == Status::Upcoming && m.session > 0 && m.session <= t + 900 && t < m.session + 7 * 3600);
        if live {
            cand(t + 90);
        } else if active {
            cand(t + 180);
        } else if let Some(s) = schedule::sessions().iter().map(|s| s.start).find(|&s| s > t) {
            cand(s - 300);
        }
    }
    let mut has_upcoming_for = std::collections::HashSet::new();
    for m in cache.matches.iter().filter(|m| is_followed(&store, m)) {
        match m.status {
            Status::Live => cand(t + 150),
            Status::Upcoming if m.session > 0 => {
                for p in [&m.p1, &m.p2] {
                    has_upcoming_for.insert(crate::model::player_key(p));
                }
                let est = m.estimate();
                let rem = est - store.lead as i64 * 60;
                if rem > t && !store.reminded.contains(&m.key()) {
                    cand(rem);
                }
                if m.session > t {
                    cand(m.session);
                } else if t < est + 6 * 3600 {
                    cand(t + 300);
                }
            }
            _ => {}
        }
    }
    if store.notify_all_results {
        if cache.matches.iter().any(|m| m.status == Status::Live) {
            cand(t + 300);
        } else if let Some(s) = schedule::sessions().iter().map(|s| s.start).find(|&s| s > t) {
            cand(s);
        }
    }
    // Gevolgde speler nog in toernooi maar volgende wedstrijd nog onbekend
    let end = chrono::DateTime::parse_from_rfc3339("2027-01-04T00:00:00Z").unwrap().timestamp();
    if t < end
        && store.players.iter().any(|p| {
            alive(&cache.matches, p) && !has_upcoming_for.contains(&crate::model::player_key(p))
        })
    {
        cand(t + 3 * 3600);
    }
    save_store(dir, &store);
    write_widget(dir, &cache, &store);
    notes.push(now_bar(&store, &cache));
    (next.map(|n| n - t).unwrap_or(0), notes)
}

/// Live Update voor de Now Bar: gevolgde live partij, anders de eerste live partij.
pub fn now_bar(store: &Store, cache: &Cache) -> Note {
    let mut live: Vec<&Match> = cache.matches.iter().filter(|m| m.status == Status::Live).collect();
    live.sort_by_key(|m| (!is_followed(store, m), m.session, m.order));
    match live.first() {
        Some(m) if store.now_bar => {
            let (a, b) = (m.s1.unwrap_or(0), m.s2.unwrap_or(0));
            let legs = match (m.l1, m.l2) {
                (Some(x), Some(y)) => format!("Legs {x}–{y} · "),
                _ => String::new(),
            };
            let avg = match (&m.avg1, &m.avg2) {
                (Some(x), Some(y)) => format!(" · gem. {x} – {y}"),
                _ => String::new(),
            };
            let flag = |p: &str| crate::countries::code_of(p).map(crate::countries::emoji).unwrap_or_default();
            let land = |p: &str| crate::countries::code_of(p).map(|c| crate::countries::flag(c).name.to_string()).unwrap_or_default();
            let who = |p: &str| {
                let l = land(p);
                if l.is_empty() { p.to_string() } else { format!("{p} ({l})") }
            };
            let mut n = note(
                NOW_ID,
                format!("{} – {}", crate::bracket::last(&m.p1), crate::bracket::last(&m.p2)),
                format!("{} – {}\n{legs}{}{avg}", who(&m.p1), who(&m.p2), round_name(m.round)),
                true,
                true,
            );
            // statusbalk-chip en tweede regel van de Now Bar: vlag, stand, vlag
            n.ongoing = Some(format!("{} {a}-{b} {}", flag(&m.p1), flag(&m.p2)).trim().to_string());
            n
        }
        _ => {
            let mut n = note(NOW_ID, String::new(), String::new(), true, false);
            n.cancel = true;
            n
        }
    }
}

pub fn toggle_match(store: &mut Store, p1: &str, p2: &str) {
    let k = pair_key(p1, p2);
    if let Some(i) = store.matches.iter().position(|x| *x == k) {
        store.matches.remove(i);
    } else {
        store.matches.push(k);
    }
}

pub fn toggle_player(store: &mut Store, name: &str) {
    if let Some(i) = store.players.iter().position(|x| same_player(x, name)) {
        store.players.remove(i);
    } else {
        store.players.push(name.to_string());
    }
}

/// Pas gebruikersinstellingen aan zonder de meldingsstatus van de achtergrond te overschrijven.
pub fn update_store(dir: &Path, f: impl FnOnce(&mut Store)) -> Store {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = load_store(dir);
    f(&mut s);
    save_store(dir, &s);
    s
}

/// Gegevens voor het startscherm-widget (gelezen door DartWidget.java).
pub fn write_widget(dir: &Path, cache: &Cache, store: &Store) {
    let t = now();
    let mut pick: Vec<&Match> = cache.matches.iter().filter(|m| m.status == Status::Live).collect();
    let mut fav: Vec<&Match> = cache
        .matches
        .iter()
        .filter(|m| m.status == Status::Upcoming && is_followed(store, m) && m.estimate() > t - 3 * 3600)
        .collect();
    fav.sort_by_key(|m| m.estimate());
    let mut next: Vec<&Match> = cache.matches.iter().filter(|m| m.status == Status::Upcoming && m.session > 0 && m.estimate() > t - 3 * 3600).collect();
    next.sort_by_key(|m| (m.session, m.order));
    for m in fav.into_iter().chain(next) {
        if pick.len() >= 7 {
            break;
        }
        if !pick.iter().any(|p| p.id == m.id) {
            pick.push(m);
        }
    }
    if pick.len() < 7 {
        let mut done: Vec<&Match> = cache.matches.iter().filter(|m| m.status == Status::Finished).collect();
        done.sort_by_key(|m| std::cmp::Reverse((m.session, m.order)));
        for m in done.into_iter().take(7 - pick.len()) {
            pick.push(m);
        }
    }
    let item = |m: &Match| {
        let left = match m.status {
            Status::Live => "LIVE".to_string(),
            Status::Finished => "Eind".to_string(),
            Status::Upcoming => crate::fmt_time(m.estimate()),
        };
        let score = match m.status {
            Status::Upcoming => String::new(),
            _ => format!("{}–{}", m.s1.unwrap_or(0), m.s2.unwrap_or(0)),
        };
        let c1 = crate::countries::code_of(&m.p1).unwrap_or("");
        let c2 = crate::countries::code_of(&m.p2).unwrap_or("");
        let when = match m.status {
            Status::Live => format!("Live · {}", round_name(m.round)),
            Status::Finished => format!("Uitslag · {}", round_name(m.round)),
            Status::Upcoming => format!("{} {}", crate::cap_day(m.estimate()), crate::fmt_time(m.estimate())),
        };
        serde_json::json!({
            "left": left,
            "p1": m.p1,
            "p2": m.p2,
            "l1": crate::bracket::last(&m.p1),
            "l2": crate::bracket::last(&m.p2),
            "e1": crate::countries::emoji(c1),
            "e2": crate::countries::emoji(c2),
            "g1": crate::countries::main2(c1),
            "g2": crate::countries::main2(c2),
            "score": score,
            "when": when,
            "round": round_name(m.round),
            "live": m.status == Status::Live,
            "fav": is_followed(store, m),
        })
    };
    let rows: Vec<serde_json::Value> = pick.iter().map(|m| item(m)).collect();
    // Eerstvolgende partij van het hele WK (live gaat voor)
    let mut upcoming: Vec<&Match> = cache.matches.iter().filter(|m| m.status == Status::Upcoming && m.session > 0).collect();
    upcoming.sort_by_key(|m| (m.session, m.order));
    let next = cache
        .matches
        .iter()
        .find(|m| m.status == Status::Live)
        .or_else(|| upcoming.first().copied())
        .map(|m| {
            let mut v = item(m);
            if m.status == Status::Live {
                if let Some(n) = upcoming.iter().find(|n| n.id != m.id) {
                    v["after"] = serde_json::json!(format!("Hierna {} – {}", crate::bracket::last(&n.p1), crate::bracket::last(&n.p2)));
                }
            }
            v
        })
        .unwrap_or(serde_json::Value::Null);
    let hero = pick.first().map(|m| item(m)).unwrap_or(serde_json::Value::Null);
    let title = if cache.matches.iter().any(|m| m.status == Status::Live) { "Nu live" } else { "WK Darts" };
    let v = serde_json::json!({ "title": title, "hero": hero, "next": next, "rows": rows });
    write(path(dir, "widget.json"), &v);
}

/// Voor het widget: gegevens verversen zonder de app te openen.
pub fn refresh_for_widget(dir: &Path) {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut store = load_store(dir);
    let mut cache = load_cache(dir);
    let _ = refresh(dir, &mut store, &mut cache, true);
    write_widget(dir, &cache, &store);
}
