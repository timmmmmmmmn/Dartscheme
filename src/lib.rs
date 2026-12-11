slint::include_modules!();

pub mod bracket;
pub mod core;
pub mod countries;
pub mod draw;
pub mod model;
pub mod news;
pub mod platform;
pub mod schedule;
pub mod http;
pub mod wiki;
pub mod live;
pub mod update;

use crate::core::{now, Cache, Store};
use crate::model::{best_of, round_name, same_player, Match, Status};
use chrono::{Datelike, NaiveDate, TimeZone, Timelike, Utc};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

// ───────────── tijd (Europe/Amsterdam) ─────────────

fn last_sunday(y: i32, m: u32) -> i64 {
    let mut d = NaiveDate::from_ymd_opt(y, m + 1, 1).unwrap().pred_opt().unwrap();
    while d.weekday() != chrono::Weekday::Sun {
        d = d.pred_opt().unwrap();
    }
    Utc.from_utc_datetime(&d.and_hms_opt(1, 0, 0).unwrap()).timestamp()
}

pub fn offset(t: i64) -> i64 {
    let y = chrono::DateTime::from_timestamp(t, 0).unwrap_or_default().year();
    if t >= last_sunday(y, 3) && t < last_sunday(y, 10) {
        7200
    } else {
        3600
    }
}

fn local(t: i64) -> chrono::NaiveDateTime {
    chrono::DateTime::from_timestamp(t + offset(t), 0).unwrap_or_default().naive_utc()
}

pub fn fmt_time(t: i64) -> String {
    let l = local(t);
    format!("{:02}:{:02}", l.hour(), l.minute())
}

const WD: [&str; 7] = ["ma", "di", "wo", "do", "vr", "za", "zo"];
const WDL: [&str; 7] = ["maandag", "dinsdag", "woensdag", "donderdag", "vrijdag", "zaterdag", "zondag"];
const MON: [&str; 12] = ["jan", "feb", "mrt", "apr", "mei", "jun", "jul", "aug", "sep", "okt", "nov", "dec"];

fn fmt_day(t: i64) -> String {
    let l = local(t);
    format!("{} {} {}", WD[l.weekday().num_days_from_monday() as usize], l.day(), MON[l.month0() as usize])
}

pub fn cap_day(t: i64) -> String {
    cap(&fmt_day(t))
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn long_day(t: i64) -> String {
    const ML: [&str; 12] = ["januari", "februari", "maart", "april", "mei", "juni", "juli", "augustus", "september", "oktober", "november", "december"];
    let l = local(t);
    format!("{} {} {}", cap(WDL[l.weekday().num_days_from_monday() as usize]), l.day(), ML[l.month0() as usize])
}

fn day_of(t: i64) -> NaiveDate {
    local(t).date()
}

fn ago(t: i64) -> String {
    let d = (now() - t).max(0);
    if t == 0 {
        String::new()
    } else if d < 3600 {
        format!("{} min", (d / 60).max(1))
    } else if d < 86400 {
        format!("{} u", d / 3600)
    } else {
        format!("{} d", d / 86400)
    }
}

// ───────────── staat ─────────────

struct Ctx {
    dir: PathBuf,
    store: Store,
    cache: Cache,
    day: usize,
    detail: Option<String>,
    player: Option<String>,
    stats: Vec<StatRow>,
    stats_state: String,
    toast_seq: i32,
    last_full: i64,
}

type Shared = Arc<Mutex<Ctx>>;

fn lock(c: &Shared) -> std::sync::MutexGuard<'_, Ctx> {
    c.lock().unwrap_or_else(|e| e.into_inner())
}

fn session_days() -> Vec<NaiveDate> {
    let mut v: Vec<NaiveDate> = schedule::sessions().iter().map(|s| day_of(s.start)).collect();
    v.dedup();
    v
}

fn hex(c: &str) -> slint::Color {
    let c = c.trim_start_matches('#');
    if c.len() != 6 {
        return slint::Color::from_argb_u8(0, 0, 0, 0);
    }
    let v = u32::from_str_radix(c, 16).unwrap_or(0);
    slint::Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub fn glow_of(name: &str) -> slint::Color {
    glow2(name).0
}

pub fn glow2(name: &str) -> (slint::Color, slint::Color) {
    match countries::code_of(name) {
        Some(c) => {
            let [a, b] = countries::main2(c);
            (hex(a), hex(b))
        }
        None => (slint::Color::from_argb_u8(0, 0, 0, 0), slint::Color::from_argb_u8(0, 0, 0, 0)),
    }
}

pub fn flag_spec(name: &str) -> FlagSpec {
    let code = countries::code_of(name).unwrap_or("");
    let f = countries::flag(code);
    let stripes: Vec<slint::Color> = f.stripes.iter().map(|c| hex(c)).collect();
    FlagSpec {
        kind: if f.kind == 1 { 0 } else { f.kind },
        vertical: f.kind == 1 || f.b == "v",
        stripes: ModelRc::new(VecModel::from(stripes)),
        a: hex(f.a),
        b: if f.b == "v" { hex("") } else { hex(f.b) },
    }
}

fn row(store: &Store, m: &Match, with_day: bool) -> MatchRow {
    let s = |x: Option<u8>| x.map(|v| v.to_string()).unwrap_or_default();
    let est = m.estimate();
    let _ = with_day;
    let meta = match m.status {
        Status::Live => format!("Nu bezig · {}", round_name(m.round)),
        _ => format!("{} · {}", cap(&fmt_day(est)), fmt_time(est)),
    };
    let time = if m.status == Status::Upcoming && m.order > 1 {
        format!("±{}", fmt_time(est))
    } else {
        fmt_time(est)
    };
    MatchRow {
        id: m.id.clone().into(),
        p1: m.p1.clone().into(),
        p2: m.p2.clone().into(),
        s1: s(m.s1).into(),
        s2: s(m.s2).into(),
        l1: s(m.l1).into(),
        l2: s(m.l2).into(),
        status: match m.status {
            Status::Upcoming => 0,
            Status::Live => 1,
            Status::Finished => 2,
        },
        w: m.winner as i32,
        time: time.into(),
        meta: meta.into(),
        fav: core::is_followed(store, m),
        f1: core::player_followed(store, &m.p1),
        f2: core::player_followed(store, &m.p2),
        fm: store.matches.contains(&m.key()),
        fl1: flag_spec(&m.p1),
        fl2: flag_spec(&m.p2),
        g1: glow2(&m.p1).0,
        g1b: glow2(&m.p1).1,
        g2: glow2(&m.p2).0,
        g2b: glow2(&m.p2).1,
    }
}

fn session_rows(ctx: &Ctx, day: NaiveDate) -> Vec<SessionRow> {
    let ses: Vec<_> = schedule::sessions().into_iter().filter(|s| day_of(s.start) == day).collect();
    let starts: Vec<i64> = schedule::sessions().iter().map(|s| s.start).collect();
    let mut out = Vec::new();
    for s in &ses {
        let mut ms: Vec<&Match> = ctx.cache.matches.iter().filter(|m| m.session == s.start).collect();
        ms.sort_by_key(|m| (m.order, m.start.unwrap_or(0)));
        let part = format!("{}{}", cap(WDL[local(s.start).weekday().num_days_from_monday() as usize]), if local(s.start).hour() < 17 { "middag" } else { "avond" });
        let rounds: Vec<&str> = s.rounds.iter().map(|r| round_name(*r)).collect();
        out.push(SessionRow {
            title: part.into(),
            time: fmt_time(s.start).into(),
            round: rounds.join(" / ").into(),
            live: ms.iter().any(|m| m.status == Status::Live),
            empty: "Partijen volgen uit de vorige ronde".into(),
            matches: ModelRc::new(VecModel::from(ms.iter().map(|m| row(&ctx.store, m, false)).collect::<Vec<_>>())),
        });
    }
    // Wedstrijden die buiten het bekende schema vallen
    let extra: Vec<&Match> = ctx
        .cache
        .matches
        .iter()
        .filter(|m| m.session != 0 && !starts.contains(&m.session) && day_of(m.session) == day)
        .collect();
    if !extra.is_empty() {
        out.push(SessionRow {
            title: "Overig".into(),
            time: fmt_time(extra[0].session).into(),
            round: round_name(extra[0].round).into(),
            live: extra.iter().any(|m| m.status == Status::Live),
            empty: "".into(),
            matches: ModelRc::new(VecModel::from(extra.iter().map(|m| row(&ctx.store, m, false)).collect::<Vec<_>>())),
        });
    }
    out
}

fn players(ctx: &Ctx, filter: i32, search: &str) -> Vec<PlayerRow> {
    let mut names: Vec<String> = Vec::new();
    for m in &ctx.cache.matches {
        for p in [&m.p1, &m.p2] {
            if !names.iter().any(|n| same_player(n, p)) {
                names.push(p.clone());
            }
        }
    }
    let q = model::fold(search).trim().to_string();
    let t = now();
    let mut rows: Vec<(String, PlayerRow)> = names
        .into_iter()
        .filter(|n| q.is_empty() || model::fold(n).contains(&q))
        .map(|n| {
            let fav = core::player_followed(&ctx.store, &n);
            let alive = core::alive(&ctx.cache.matches, &n);
            let mut mine: Vec<&Match> = ctx.cache.matches.iter().filter(|m| m.has(&n)).collect();
            mine.sort_by_key(|m| m.estimate());
            let opp = |m: &Match| if same_player(&m.p1, &n) { m.p2.clone() } else { m.p1.clone() };
            let sub = if !alive {
                let last = mine.iter().rev().find(|m| m.status == Status::Finished);
                match last {
                    Some(m) => format!("Uitgeschakeld · {} · {}", round_name(m.round), score_for(m, &n)),
                    None => "Uitgeschakeld".into(),
                }
            } else if let Some(m) = mine.iter().find(|m| m.status == Status::Live) {
                format!("Nu live tegen {} · {}", opp(m), score_for(m, &n))
            } else if let Some(m) = mine.iter().find(|m| m.status == Status::Upcoming && m.estimate() > t - 4 * 3600) {
                format!("{} {} · tegen {}", fmt_day(m.estimate()), fmt_time(m.estimate()), opp(m))
            } else if let Some(m) = mine.iter().rev().find(|m| m.status == Status::Finished) {
                format!("Door · won {} in {}", score_for(m, &n), round_name(m.round).to_lowercase())
            } else {
                "Wacht op volgende ronde".into()
            };
            let sort = format!("{}{}", if fav { "0" } else { "1" }, model::player_key(&n).split('.').nth(1).unwrap_or(""));
            let flag = flag_spec(&n);
            let (g, gb) = glow2(&n);
            (sort, PlayerRow { name: n.into(), fav, sub: sub.into(), out: !alive, flag, g, gb })
        })
        .filter(|(_, r)| match filter {
            1 => r.fav,
            2 => !r.out,
            _ => true,
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows.into_iter().map(|r| r.1).collect()
}

fn score_for(m: &Match, name: &str) -> String {
    let (a, b) = (m.s1.unwrap_or(0), m.s2.unwrap_or(0));
    if same_player(&m.p1, name) {
        format!("{a}–{b}")
    } else {
        format!("{b}–{a}")
    }
}

fn render(ui: &AppWindow, ctx: &mut Ctx) {
    let app = ui.global::<App>();
    let t = now();
    let ms = &ctx.cache.matches;
    let sessions = schedule::sessions();
    let first = sessions.first().map(|s| s.start).unwrap_or(0);
    let final_ = sessions.last().map(|s| s.start).unwrap_or(0);
    let days = session_days();
    let today = day_of(t);

    // Hero
    let done = ms.iter().filter(|m| m.status == Status::Finished).count();
    let live_n = ms.iter().filter(|m| m.status == Status::Live).count();
    let champion = ms.iter().find(|m| m.round == 7 && m.status == Status::Finished);
    if let Some(f) = champion {
        let (w, l) = if f.winner == 1 { (&f.p1, &f.p2) } else { (&f.p2, &f.p1) };
        app.set_hero_big(format!("{w} is wereldkampioen").into());
        app.set_hero_sub(format!("{} gewonnen van {l} in de finale.", score_for(f, w)).into());
        app.set_progress(1.0);
    } else if t < first {
        let d = first - t;
        let big = if d >= 2 * 86400 {
            format!("Nog {} dagen", d / 86400)
        } else if d >= 86400 {
            "Morgen begint het WK".to_string()
        } else if d >= 3600 {
            format!("Nog {} uur", d / 3600)
        } else {
            format!("Nog {} minuten", (d / 60).max(1))
        };
        app.set_hero_big(big.into());
        app.set_hero_sub(format!("{} om {} gooit Alexandra Palace de eerste pijl.", long_day(first), fmt_time(first)).into());
        app.set_progress(0.0);
    } else {
        let n = days.iter().filter(|d| **d <= today).count();
        app.set_hero_big(format!("Speeldag {n} van {}", days.len()).into());
        let next = sessions.iter().find(|s| s.start > t);
        let sub = if let Some(m) = ms.iter().find(|m| m.status == Status::Live) {
            format!("Nu live: {} tegen {}.", m.p1, m.p2)
        } else if let Some(s) = next {
            format!("Volgende sessie {} om {}.", long_day(s.start).to_lowercase(), fmt_time(s.start))
        } else {
            format!("Finale {} om {}.", long_day(final_).to_lowercase(), fmt_time(final_))
        };
        app.set_hero_sub(sub.into());
        app.set_progress(done as f32 / 127.0);
    }

    let on_air = live_n > 0 || sessions.iter().any(|s| t >= s.start - 1800 && t < s.start + 5 * 3600);
    app.set_on_air(on_air);
    {
        let mut up: Vec<&Match> = ms.iter().filter(|m| m.status == Status::Upcoming && m.session > 0).collect();
        up.sort_by_key(|m| (m.session, m.order));
        let feat = ms.iter().find(|m| m.status == Status::Live).or_else(|| up.first().copied());
        if let Some(m) = feat {
            app.set_hero_g1(glow2(&m.p1).0);
            app.set_hero_g1b(glow2(&m.p1).1);
            app.set_hero_g2(glow2(&m.p2).0);
            app.set_hero_g2b(glow2(&m.p2).1);
        }
    }
    {
        let mut up: Vec<&Match> = ms.iter().filter(|m| m.status == Status::Upcoming && m.session > 0).collect();
        up.sort_by_key(|m| (m.session, m.order));
        let mut lv: Vec<&Match> = ms.iter().filter(|m| m.status == Status::Live).collect();
        lv.sort_by_key(|m| (m.session, m.order));
        let feat = lv.first().copied().or_else(|| up.first().copied());
        let mode = champion.is_none() && feat.is_some() && t >= first - 3 * 3600;
        app.set_hero_mode(if mode { 1 } else { 0 });
        if let Some(m) = feat {
            app.set_hero_match(row(&ctx.store, m, false));
            let label = if m.status == Status::Live {
                format!("Nu bezig · {}", round_name(m.round))
            } else {
                format!("Volgende partij · {} {}", cap_day(m.estimate()), fmt_time(m.estimate()))
            };
            app.set_hero_label(label.into());
            let after = up.iter().find(|n| n.id != m.id);
            app.set_hero_next(match after {
                Some(n) => format!("Hierna {} – {} · {}", bracket::last(&n.p1), bracket::last(&n.p2), fmt_time(n.estimate())).into(),
                None => "".into(),
            });
        }
    }
    let mk = |v: Vec<MatchRow>| ModelRc::new(VecModel::from(v));
    let live: Vec<MatchRow> = ms.iter().filter(|m| m.status == Status::Live).map(|m| row(&ctx.store, m, false)).collect();
    app.set_live(mk(live));

    let mut mine: Vec<&Match> = ms
        .iter()
        .filter(|m| core::is_followed(&ctx.store, m) && m.status == Status::Upcoming && m.estimate() > t - 6 * 3600)
        .collect();
    mine.sort_by_key(|m| m.estimate());
    app.set_mine(mk(mine.iter().take(6).map(|m| row(&ctx.store, m, true)).collect()));
    app.set_follow_count((ctx.store.players.len() + ctx.store.matches.len()) as i32);

    let (title, tday) = if days.contains(&today) {
        ("Vandaag".to_string(), today)
    } else if let Some(d) = days.iter().find(|d| **d > today) {
        let s = sessions.iter().find(|s| day_of(s.start) == *d).unwrap();
        (long_day(s.start), *d)
    } else {
        ("Finaledag".to_string(), *days.last().unwrap())
    };
    app.set_today_title(title.into());
    app.set_today(ModelRc::new(VecModel::from(session_rows(ctx, tday))));

    let mut recent: Vec<&Match> = ms.iter().filter(|m| m.status == Status::Finished).collect();
    recent.sort_by_key(|m| std::cmp::Reverse((m.start.unwrap_or(m.session), m.order)));
    app.set_recent(mk(recent.iter().take(6).map(|m| row(&ctx.store, m, true)).collect()));

    // Schema
    let dayrows: Vec<DayRow> = days
        .iter()
        .map(|d| {
            let s = sessions.iter().find(|s| day_of(s.start) == *d).unwrap();
            let l = local(s.start);
            DayRow {
                wd: WD[l.weekday().num_days_from_monday() as usize].into(),
                d: l.day().to_string().into(),
                m: if *d == today { "VANDAAG".into() } else { MON[l.month0() as usize].to_uppercase().into() },
                live: *d == today && live_n > 0,
                past: *d < today,
            }
        })
        .collect();
    app.set_days(ModelRc::new(VecModel::from(dayrows)));
    let di = ctx.day.min(days.len().saturating_sub(1));
    app.set_day(di as i32);
    app.set_day_sessions(ModelRc::new(VecModel::from(session_rows(ctx, days[di]))));

    // Nieuws
    let news: Vec<NewsRow> = ctx
        .cache
        .news
        .iter()
        .map(|n| NewsRow { title: n.title.clone().into(), source: n.source.clone().into(), ago: ago(n.ts).into(), url: n.link.clone().into() })
        .collect();
    app.set_news_state("Nieuws wordt geladen".into());
    app.set_news(ModelRc::new(VecModel::from(news)));

    // Spelers
    let search = app.get_search().to_string();
    app.set_players(ModelRc::new(VecModel::from(players(ctx, 0, &search))));
    app.set_fav_players(ModelRc::new(VecModel::from(players(ctx, 1, ""))));

    // Instellingen
    app.set_lead(ctx.store.lead as i32);
    app.set_n_live(ctx.store.notify_live);
    app.set_n_sets(ctx.store.notify_sets);
    app.set_n_all(ctx.store.notify_all_results);
    app.set_n_nowbar(ctx.store.now_bar);

    app.set_updated(if ctx.cache.updated == 0 { "Nog niet bijgewerkt".into() } else { format!("Bijgewerkt om {}", fmt_time(ctx.cache.updated)).into() });

    // Detail
    if let Some(id) = &ctx.detail {
        if let Some(m) = ms.iter().find(|m| &m.id == id) {
            app.set_detail(row(&ctx.store, m, false));
            let est = m.estimate();
            app.set_detail_when(
                format!("{} · {} · eerste tot {} sets", cap(&fmt_day(est)), round_name(m.round), best_of(m.round) / 2 + 1)
                .into(),
            );
        }
    }
    if let Some(p) = &ctx.player {
        let (info, path) = player_info(ctx, p);
        app.set_player(info);
        app.set_player_path(ModelRc::new(VecModel::from(path)));
    }
    app.set_bracket(ModelRc::new(VecModel::from(bracket_cols(ctx, app.get_section()))));
    app.set_stats(ModelRc::new(VecModel::from(ctx.stats.clone())));
    app.set_stats_state(ctx.stats_state.clone().into());
}

fn rerender(weak: &slint::Weak<AppWindow>, ctx: &Shared) {
    let weak = weak.clone();
    let ctx = ctx.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak.upgrade() {
            render(&ui, &mut lock(&ctx));
        }
    });
}

fn toast(weak: &slint::Weak<AppWindow>, ctx: &Shared, msg: String) {
    let weak = weak.clone();
    let ctx = ctx.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak.upgrade() {
            let mut c = lock(&ctx);
            c.toast_seq += 1;
            let app = ui.global::<App>();
            app.set_toast(msg.into());
            app.set_toast_seq(c.toast_seq);
        }
    });
}

fn set_loading(weak: &slint::Weak<AppWindow>, v: bool) {
    let weak = weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak.upgrade() {
            ui.global::<App>().set_loading(v);
        }
    });
}

static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn refresh(weak: &slint::Weak<AppWindow>, ctx: &Shared, full: bool, news: bool, manual: bool) {
    if BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let weak = weak.clone();
    let ctx = ctx.clone();
    set_loading(&weak, true);
    std::thread::spawn(move || {
        let (dir, mut store, mut cache) = {
            let c = lock(&ctx);
            (c.dir.clone(), c.store.clone(), c.cache.clone())
        };
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _g = core::LOCK.lock().unwrap_or_else(|e| e.into_inner());
            core::refresh(&dir, &mut store, &mut cache, full)
        }))
        .unwrap_or_else(|_| Err("onverwachte fout".into()));
        let news_res = if news {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| core::refresh_news(&mut cache))).unwrap_or_else(|_| Err("nieuws".into()))
        } else {
            Ok(())
        };
        {
            let ids = store.ids;
            let mut c = lock(&ctx);
            if res.is_ok() || news_res.is_ok() {
                c.cache = cache;
                core::save_cache(&dir, &c.cache);
                core::write_widget(&dir, &c.cache, &c.store);
                platform::update_widget();
            }
            if full && res.is_ok() {
                c.last_full = now();
            }
            if c.store.ids.is_none() && ids.is_some() {
                c.store = core::update_store(&dir, |s| s.ids = ids);
            }
        }
        BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
        set_loading(&weak, false);
        rerender(&weak, &ctx);
        match (res, manual) {
            (Err(e), true) => {
                log::warn!("refresh: {e}");
                toast(&weak, &ctx, "Bijwerken lukt nu niet".into())
            }
            (Err(e), false) => log::warn!("refresh: {e}"),
            (Ok(_), true) => toast(&weak, &ctx, "Bijgewerkt".into()),
            _ => {}
        }
        load_stats(&weak, &ctx);
    });
}

fn load_stats(weak: &slint::Weak<AppWindow>, ctx: &Shared) {
    {
        let mut c = lock(ctx);
        let Some(id) = c.detail.clone() else { return };
        let Some(m) = c.cache.matches.iter().find(|m| m.id == id).cloned() else { return };
        let num = |s: &str| s.parse::<f32>().unwrap_or(0.0);
        let mut rows = Vec::new();
        if let (Some(a), Some(b)) = (&m.avg1, &m.avg2) {
            let (x, y) = (num(a), num(b));
            rows.push(StatRow { name: "Gemiddelde".into(), a: a.clone().into(), b: b.clone().into(), fa: if x + y > 0.0 { x / (x + y) } else { 0.5 } });
        }
        let frac = |x: f32, y: f32| if x + y > 0.0 { x / (x + y) } else { 0.5 };
        if let Some((a, b)) = m.t180 {
            rows.push(StatRow { name: "180's".into(), a: a.to_string().into(), b: b.to_string().into(), fa: frac(a as f32, b as f32) });
        }
        if let Some((a, b)) = m.hi_co {
            rows.push(StatRow { name: "Hoogste finish".into(), a: a.to_string().into(), b: b.to_string().into(), fa: frac(a as f32, b as f32) });
        }
        if let Some((a, b)) = &m.co {
            let p = |s: &str| s.trim_end_matches('%').parse::<f32>().unwrap_or(0.0);
            rows.push(StatRow { name: "Finishpercentage".into(), a: a.clone().into(), b: b.clone().into(), fa: frac(p(a), p(b)) });
        }
        for (i, (a, b)) in m.sets.iter().enumerate() {
            rows.push(StatRow {
                name: format!("Set {}", i + 1).into(),
                a: a.to_string().into(),
                b: b.to_string().into(),
                fa: if a + b > 0 { *a as f32 / (*a + *b) as f32 } else { 0.5 },
            });
        }
        c.stats_state = if rows.is_empty() && m.status == Status::Upcoming {
            "Statistieken volgen zodra de partij begint".into()
        } else {
            String::new()
        };
        c.stats = rows;
    }
    rerender(weak, ctx);
}

fn set_update_state(weak: &slint::Weak<AppWindow>, s: &str) {
    let weak = weak.clone();
    let s = s.to_string();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak.upgrade() {
            ui.global::<App>().set_update_state(s.into());
        }
    });
}

static UPDATING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn check_update(weak: &slint::Weak<AppWindow>, ctx: &Shared, manual: bool) {
    if UPDATING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let weak = weak.clone();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let current = platform::version_code();
        let dir = lock(&ctx).dir.clone();
        set_update_state(&weak, "Controleren…");
        let res = update::latest(&http::agent());
        {
            let mut x = lock(&ctx);
            x.store = core::update_store(&dir, |s| s.update_checked = now());
        }
        match res {
            Ok(Some(r)) if current > 0 && r.code > current => {
                set_update_state(&weak, &format!("{} downloaden…", r.name));
                let apk = dir.join("update.apk");
                match update::download(&r.url, &apk) {
                    Ok(()) => {
                        set_update_state(&weak, &format!("{} klaar", r.name));
                        toast(&weak, &ctx, format!("Versie {} installeren", r.name));
                        platform::install_apk(&apk.to_string_lossy());
                    }
                    Err(_) => {
                        set_update_state(&weak, "Download mislukt");
                        if manual {
                            toast(&weak, &ctx, "Update downloaden mislukt".into());
                        }
                    }
                }
            }
            Ok(_) => {
                set_update_state(&weak, "Nieuwste versie");
                if manual {
                    toast(&weak, &ctx, "Je hebt de nieuwste versie".into());
                }
            }
            Err(_) => {
                set_update_state(&weak, "Niet bereikbaar");
                if manual {
                    toast(&weak, &ctx, "Kan niet controleren op updates".into());
                }
            }
        }
        UPDATING.store(false, std::sync::atomic::Ordering::SeqCst);
    });
}

/// De achtergrondcontrole bepaalt zelf of en wanneer hij weer moet draaien
/// (meldingen, widgets, Now Bar); buiten sessies slaapt hij tot de volgende sessie.
fn reschedule(_store: &Store) {
    platform::schedule_check(3_000);
}

pub fn run(dir: PathBuf) {
    let _ = std::fs::create_dir_all(&dir);
    let store = core::load_store(&dir);
    #[allow(unused_mut)]
    let mut cache = core::load_cache(&dir);
    #[cfg(not(target_os = "android"))]
    if std::env::var("WKDARTS_DEMO").is_ok() {
        for (i, m) in cache.matches.iter_mut().enumerate().take(5) {
            m.status = if i < 3 { Status::Finished } else if i == 3 { Status::Live } else { Status::Upcoming };
            if i < 4 {
                m.s1 = Some([3, 1, 3, 2][i]);
                m.s2 = Some([1, 3, 0, 1][i]);
                m.winner = if i < 3 { if m.s1 > m.s2 { 1 } else { 2 } } else { 0 };
                m.start = Some(m.session + i as i64 * 3000);
            }
            if i == 3 {
                m.l1 = Some(2);
                m.l2 = Some(1);
            }
        }
        cache.news = vec![
            model::NewsItem { title: "Van Gerwen voelt zich klaar voor Ally Pally: 'Ik heb weer plezier in het spel'".into(), source: "NOS".into(), link: "https://nos.nl".into(), ts: now() - 1500 },
            model::NewsItem { title: "Gian van Veen hoopt op revanche na verloren finale".into(), source: "Dartsnieuws.com".into(), link: "https://example.com".into(), ts: now() - 7600 },
        ];
    }
    let days = session_days();
    let t = now();
    let today = day_of(t);
    let day = days.iter().position(|d| *d >= today).unwrap_or(days.len() - 1);
    let ctx: Shared = Arc::new(Mutex::new(Ctx {
        dir: dir.clone(),
        store,
        cache,
        day,
        detail: None,
        player: None,
        stats: vec![],
        stats_state: String::new(),
        toast_seq: 0,
        last_full: 0,
    }));

    let ui = AppWindow::new().expect("ui");
    render(&ui, &mut lock(&ctx));
    let weak = ui.as_weak();
    let app = ui.global::<App>();

    {
        let (w, c) = (weak.clone(), ctx.clone());
        app.on_refresh(move || refresh(&w, &c, true, true, true));
    }
    {
        let (w, c) = (weak.clone(), ctx.clone());
        app.on_select_day(move |i| {
            lock(&c).day = i.max(0) as usize;
            if let Some(ui) = w.upgrade() {
                render(&ui, &mut lock(&c));
            }
        });
    }
    {
        let (w, c) = (weak.clone(), ctx.clone());
        app.on_open_match(move |id| {
            {
                let mut x = lock(&c);
                x.detail = Some(id.to_string());
                x.stats.clear();
                x.stats_state = "".into();
            }
            if let Some(ui) = w.upgrade() {
                render(&ui, &mut lock(&c));
                ui.global::<App>().set_detail_open(true);
            }
            load_stats(&w, &c);
        });
    }
    {
        let (w, c) = (weak.clone(), ctx.clone());
        app.on_toggle_match(move |id| {
            let mut x = lock(&c);
            let Some(m) = x.cache.matches.iter().find(|m| m.id == id.as_str()).cloned() else { return };
            let first = x.store.players.is_empty() && x.store.matches.is_empty();
            let dir = x.dir.clone();
            x.store = core::update_store(&dir, |s| core::toggle_match(s, &m.p1, &m.p2));
            if first {
                platform::request_permission();
            }
            reschedule(&x.store);
            if let Some(ui) = w.upgrade() {
                render(&ui, &mut x);
            }
        });
    }
    {
        let (w, c) = (weak.clone(), ctx.clone());
        app.on_toggle_player(move |name| {
            let mut x = lock(&c);
            let first = x.store.players.is_empty() && x.store.matches.is_empty();
            let dir = x.dir.clone();
            let was = core::player_followed(&x.store, &name);
            x.store = core::update_store(&dir, |s| core::toggle_player(s, &name));
            if first {
                platform::request_permission();
            }
            reschedule(&x.store);
            if let Some(ui) = w.upgrade() {
                render(&ui, &mut x);
            }
            drop(x);
            toast(&w, &c, if was { format!("{name} niet meer gevolgd") } else { format!("Je volgt nu {name}") });
        });
    }
    app.on_open_url(|u| platform::open_url(&u));
    {
        let (w, c) = (weak.clone(), ctx.clone());
        app.on_open_player(move |name| {
            lock(&c).player = Some(name.to_string());
            if let Some(ui) = w.upgrade() {
                render(&ui, &mut lock(&c));
                ui.global::<App>().set_player_open(true);
            }
        });
    }
    {
        let (w, c) = (weak.clone(), ctx.clone());
        app.on_section_changed(move || {
            if let Some(ui) = w.upgrade() {
                let x = lock(&c);
                let a = ui.global::<App>();
                a.set_bracket(ModelRc::new(VecModel::from(bracket_cols(&x, a.get_section()))));
            }
        });
    }
    app.on_watch(|| platform::open_viaplay());
    {
        let (w, c) = (weak.clone(), ctx.clone());
        app.on_check_update(move || check_update(&w, &c, true));
    }
    {
        let (w, c) = (weak.clone(), ctx.clone());
        app.on_auto_update_changed(move |on| {
            let mut x = lock(&c);
            let dir = x.dir.clone();
            x.store = core::update_store(&dir, |s| s.auto_update = on);
            drop(x);
            if on {
                check_update(&w, &c, false);
            }
        });
    }
    app.on_ask_permission(|| platform::request_permission());
    {
        let (w, c) = (weak.clone(), ctx.clone());
        app.on_settings_changed(move || {
            let Some(ui) = w.upgrade() else { return };
            let a = ui.global::<App>();
            let (lead, nl, ns, na, nb) = (a.get_lead().max(1) as u32, a.get_n_live(), a.get_n_sets(), a.get_n_all(), a.get_n_nowbar());
            let mut x = lock(&c);
            let dir = x.dir.clone();
            x.store = core::update_store(&dir, |s| {
                if s.lead != lead {
                    s.reminded.clear();
                }
                s.lead = lead;
                s.notify_live = nl;
                s.notify_sets = ns;
                s.notify_all_results = na;
                s.now_bar = nb;
            });
            reschedule(&x.store);
            render(&ui, &mut x);
        });
    }
    {
        let (w, c) = (weak.clone(), ctx.clone());
        app.on_query_changed(move || {
            let Some(ui) = w.upgrade() else { return };
            let a = ui.global::<App>();
            let x = lock(&c);
            a.set_players(ModelRc::new(VecModel::from(players(&x, 0, &a.get_search()))));
        });
    }

    #[cfg(not(target_os = "android"))]
    if let Ok(t) = std::env::var("WKDARTS_TAB") {
        app.set_tab(t.parse().unwrap_or(0));
    }
    #[cfg(not(target_os = "android"))]
    if let Ok(p) = std::env::var("WKDARTS_PLAYER") {
        app.invoke_open_player(p.into());
    }
    #[cfg(not(target_os = "android"))]
    if let Ok(m) = std::env::var("WKDARTS_MODE") {
        app.set_schedule_mode(m.parse().unwrap_or(0));
    }
    #[cfg(not(target_os = "android"))]
    if let Ok(id) = std::env::var("WKDARTS_OPEN") {
        app.invoke_open_match(id.into());
    }

    let code = platform::version_code();
    app.set_version(if code > 0 { format!("1.0.{code}").into() } else { "ontwikkelversie".into() });
    app.set_auto_update(lock(&ctx).store.auto_update);
    if lock(&ctx).store.auto_update && now() - lock(&ctx).store.update_checked > 6 * 3600 {
        check_update(&weak, &ctx, false);
    }

    // Eerste lading + automatisch verversen
    refresh(&weak, &ctx, true, true, false);
    reschedule(&lock(&ctx).store);
    let timer = slint::Timer::default();
    {
        let (w, c) = (weak.clone(), ctx.clone());
        let mut tick: u32 = 0;
        timer.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(30), move || {
            tick += 1;
            let (live, since_full, in_session) = {
                let x = lock(&c);
                let t = now();
                (
                    x.cache.matches.iter().any(|m| m.status == Status::Live),
                    t - x.last_full,
                    schedule::sessions().iter().any(|s| t >= s.start - 900 && t < s.start + 6 * 3600),
                )
            };
            if live || in_session {
                refresh(&w, &c, since_full > 300, tick % 20 == 0, false);
            } else if since_full > 1800 {
                refresh(&w, &c, true, true, false);
            } else if let Some(ui) = w.upgrade() {
                render(&ui, &mut lock(&c));
            }
        });
    }
    ui.run().expect("run");
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("dartscheme"),
    );
    let dir = app.internal_data_path().unwrap_or_else(|| PathBuf::from("/data/local/tmp/dartscheme"));
    platform::set_android(app.vm_as_ptr() as usize, app.activity_as_ptr() as usize);
    slint::android::init(app).expect("slint android");
    run(dir);
}

// ───────────── speler & bracket ─────────────

const ROUND_DATES: [&str; 8] = ["", "11–19 dec", "20–23 dec", "27–29 dec", "29–30 dec", "1 jan", "2 jan", "3 jan"];

fn player_info(ctx: &Ctx, name: &str) -> (PlayerInfo, Vec<PathRow>) {
    let ms = &ctx.cache.matches;
    let code = countries::code_of(name).unwrap_or("");
    let fl = countries::flag(code);
    let m2 = countries::main2(code);
    let g = |i: usize| hex(m2[i % 2]);
    let mine: Vec<&Match> = ms.iter().filter(|m| m.has(name)).collect();
    let played: Vec<&&Match> = mine.iter().filter(|m| m.status == Status::Finished).collect();
    let won = played
        .iter()
        .filter(|m| (m.winner == 1 && same_player(&m.p1, name)) || (m.winner == 2 && same_player(&m.p2, name)))
        .count();
    let avgs: Vec<f32> = mine
        .iter()
        .filter_map(|m| if same_player(&m.p1, name) { m.avg1.as_ref() } else { m.avg2.as_ref() })
        .filter_map(|a| a.parse::<f32>().ok())
        .collect();
    let avg = if avgs.is_empty() { "–".to_string() } else { format!("{:.2}", avgs.iter().sum::<f32>() / avgs.len() as f32) };
    let best = avgs.iter().cloned().fold(None, |b: Option<f32>, x| Some(b.map_or(x, |b| b.max(x))));
    let seed = bracket::seed_of(name);
    let seed_txt = match seed {
        "" => "Ongeplaatst".to_string(),
        "Q" => "Kwalificant".to_string(),
        s => format!("Geplaatst als {s}"),
    };
    let alive = core::alive(ms, name);
    let path = bracket::path(ms, name);
    let status = if !alive {
        let r = path.last().map(|s| s.round).unwrap_or(1);
        format!("Uitgeschakeld in de {}", round_name(r).to_lowercase())
    } else if let Some(s) = path.iter().find(|s| s.state == 3) {
        format!("Nu live in de {}", round_name(s.round).to_lowercase())
    } else if let Some(s) = path.iter().find(|s| s.state == 4) {
        if s.round == 7 { "Staat in de finale".to_string() } else { format!("Speelt de {}", round_name(s.round).to_lowercase()) }
    } else {
        "Wereldkampioen".to_string()
    };
    let info = PlayerInfo {
        name: name.into(),
        country: fl.name.into(),
        flag: flag_spec(name),
        seed: seed_txt.into(),
        fav: core::player_followed(&ctx.store, name),
        played: played.len().to_string().into(),
        won: won.to_string().into(),
        avg: avg.into(),
        best: best.map(|b| format!("{b:.2}")).unwrap_or("–".into()).into(),
        status: status.into(),
        g1: g(0),
        g2: g(1),
        g3: g(2),
    };
    let rows = path
        .iter()
        .map(|s| {
            let (score, when, id) = match &s.m {
                Some(m) if m.status != Status::Upcoming => (score_for(m, name), String::new(), m.id.clone()),
                Some(m) => (String::new(), format!("{} {}", fmt_day(m.estimate()), fmt_time(m.estimate())), m.id.clone()),
                None => (String::new(), ROUND_DATES[s.round as usize].to_string(), String::new()),
            };
            PathRow {
                round: round_name(s.round).into(),
                opp: s.label.clone().into(),
                flag: s.opponent.as_deref().map(flag_spec).unwrap_or_else(|| flag_spec("")),
                known: s.opponent.is_some(),
                score: score.into(),
                when: when.into(),
                state: s.state,
                id: id.into(),
            }
        })
        .collect();
    (info, rows)
}

fn bracket_cols(ctx: &Ctx, section: i32) -> Vec<BCol> {
    let ms = &ctx.cache.matches;
    let rounds: Vec<(u32, std::ops::Range<usize>)> = if section < 8 {
        let s = section.max(0) as usize;
        (1..=4u32).map(|r| (r, (s * 16) >> r..((s + 1) * 16) >> r)).collect()
    } else {
        (5..=7u32).map(|r| (r, 0..(128 >> r))).collect()
    };
    rounds
        .into_iter()
        .map(|(r, js)| {
            let items: Vec<BMatch> = js
                .map(|j| {
                    let (a, b) = bracket::sides(ms, r, j);
                    let m = match (&a, &b) {
                        (Some(a), Some(b)) => bracket::find(ms, a, b),
                        _ => None,
                    };
                    let swap = matches!((m, &a), (Some(m), Some(a)) if !same_player(&m.p1, a));
                    let (s1, s2, w, st, id) = match m {
                        Some(m) => {
                            let (x, y) = (m.s1.map(|v| v.to_string()).unwrap_or_default(), m.s2.map(|v| v.to_string()).unwrap_or_default());
                            let w = m.winner as i32;
                            let st = match m.status {
                                Status::Upcoming => 0,
                                Status::Live => 1,
                                Status::Finished => 2,
                            };
                            if swap {
                                (y, x, if w == 1 { 2 } else if w == 2 { 1 } else { 0 }, st, m.id.clone())
                            } else {
                                (x, y, w, st, m.id.clone())
                            }
                        }
                        None => (String::new(), String::new(), 0, 0, String::new()),
                    };
                    BMatch {
                        id: id.into(),
                        p1: a.clone().unwrap_or("Nog onbekend".into()).into(),
                        p2: b.clone().unwrap_or("Nog onbekend".into()).into(),
                        fl1: flag_spec(a.as_deref().unwrap_or("")),
                        fl2: flag_spec(b.as_deref().unwrap_or("")),
                        g1: glow2(a.as_deref().unwrap_or("")).0,
                        g1b: glow2(a.as_deref().unwrap_or("")).1,
                        g2: glow2(b.as_deref().unwrap_or("")).0,
                        g2b: glow2(b.as_deref().unwrap_or("")).1,
                        k1: a.is_some(),
                        k2: b.is_some(),
                        s1: s1.into(),
                        s2: s2.into(),
                        w,
                        status: st,
                    }
                })
                .collect();
            BCol { title: round_name(r as u8).into(), items: ModelRc::new(VecModel::from(items)) }
        })
        .collect()
}
