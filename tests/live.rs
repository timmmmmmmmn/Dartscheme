use dartscheme::live::*;
use dartscheme::model::{Match, Status};

#[test]
fn regels() {
    let l = parse_line("*Cullen 1-0 (2-1) Morris").unwrap();
    assert_eq!((l.n1.as_str(), l.n2.as_str(), l.s, l.l), ("Cullen", "Morris", (1, 0), Some((2, 1))));
    let l = parse_line("LIVE: Joe Cullen 1-0 Tommy Morris ").unwrap();
    assert_eq!((l.n1.as_str(), l.n2.as_str(), l.l), ("Joe Cullen", "Tommy Morris", None));
    let l = parse_line("Van Gerwen 2–1 (0–0) De Graaf*").unwrap();
    assert_eq!((l.n1.as_str(), l.s), ("Van Gerwen", (2, 1)));
    assert!(parse_line("published at 19:35 GMT").is_none());
    assert!(parse_line("Matches are best of five sets").is_none());
    assert!(parse_line("He won 3-0 last year in London").is_none());
}

#[test]
fn namen() {
    assert!(name_match("Van Gerwen", "Michael van Gerwen"));
    assert!(name_match("R Smith", "Ross Smith"));
    assert!(!name_match("R Smith", "Michael Smith"));
    assert!(name_match("Cullen", "Joe Cullen"));
    assert!(!name_match("Kist", "Luke Littler"));
}

fn m(p1: &str, p2: &str, session: i64) -> Match {
    Match { id: p1.into(), round: 1, session, order: 1, p1: p1.into(), p2: p2.into(), ..Default::default() }
}

#[test]
fn blog_verwerken() {
    let html = r#"<script>{"coverageStartTime":"2026-12-11T19:00:00.000Z","coverageEndTime":"2026-12-11T23:30:00.000Z"}</script>
<ul><li><p>LIVE: Joe Cullen 1-0 Tommy Morris </p></li></ul>
<p>*Cullen 1-0 (1-0) Morris</p><p>Some text</p><p>*Cullen 1-0 (3-2) Morris</p><p>Cullen 0-0 (2-2) Morris*</p>
<p><b>Hopp 3-1 Ritchie</b></p>"#;
    let lines: Vec<Line> = text_lines(html).iter().filter_map(|l| parse_line(l)).collect();
    let s = 1797015600; // 11 dec 19:00 UTC
    let mut ms = vec![m("Joe Cullen", "Tommy Morris", s), m("Max Hopp", "Greg Ritchie", s), m("Luke Littler", "Christian Kist", s)];
    let n = apply_bbc(&mut ms, (s, s + 4 * 3600), &lines);
    assert_eq!(n, 2);
    assert_eq!(ms[0].status, Status::Live);
    assert_eq!((ms[0].s1, ms[0].s2, ms[0].l1, ms[0].l2), (Some(1), Some(0), Some(1), Some(0)));
    assert_eq!((ms[1].status, ms[1].winner, ms[1].s1), (Status::Finished, 1, Some(3)));
    assert_eq!(ms[2].status, Status::Upcoming);
}

#[test]
fn assendelft() {
    let v: serde_json::Value = serde_json::from_str(r#"{"0":{"id":1,"game_time":"2026-12-11T19:20:00.000000Z","status":3,"players":[
      {"name":"Tommy Morris","game_stats":{"order":2,"stats":{"three_dart_average":92.13,"180_plus_thrown":1,"checkout_percentage":20,"highest_checkout":96}}},
      {"name":"Joe Cullen","game_stats":{"order":1,"stats":{"three_dart_average":96.12,"180_plus_thrown":2,"checkout_percentage":50,"highest_checkout":112}}}]},
      "1":{"id":2,"game_time":"2026-12-11T21:05:00.000000Z","status":0,"players":[{"name":"Luke Littler","game_stats":{"order":1,"stats":null}},{"name":"Christian Kist","game_stats":{"order":2,"stats":null}}]}}"#).unwrap();
    let g = parse_games(&v);
    assert_eq!(g.len(), 2);
    let s = 1797015600;
    let mut ms = vec![m("Tommy Morris", "Joe Cullen", s), m("Luke Littler", "Christian Kist", s)];
    apply_games(&mut ms, &g);
    assert_eq!(ms[0].status, Status::Live);
    assert_eq!(ms[0].avg1.as_deref(), Some("92.13"));
    assert_eq!(ms[0].t180, Some((1, 2)));
    assert_eq!(ms[1].estimate(), s + 2 * 3600 + 5 * 60);
}

#[test]
fn geen_paniek_op_rare_invoer() {
    let rare = ["", "<", "<script", "*", "LIVE:", "A 1-", "A 1-2 (", "A 1-2 (3-", "Ä 1–2 (1–1) Ö*", "é 9-9 ü", "<p>Cullen 1-0 (1-0) Morris</p><", "€€€ 1-1 €€€", "/sport/darts/live/"];
    for r in rare {
        let _ = parse_line(r);
        let _ = text_lines(r);
    }
    let mut s = String::new();
    for i in 0..3000u32 {
        s.push(char::from_u32(32 + (i * 7919) % 2000).unwrap_or('x'));
        if i % 37 == 0 { s.push_str(" 1-0 (2-1) "); }
        if i % 53 == 0 { s.push('<'); }
    }
    for l in text_lines(&s) { let _ = parse_line(&l); }
}

#[test]
fn wikipedia_draait_uitslag_niet_terug() {
    let mut ms = vec![m("Joe Cullen", "Tommy Morris", 1797015600)];
    ms[0].status = Status::Finished;
    ms[0].winner = 1;
    ms[0].s1 = Some(3);
    ms[0].s2 = Some(1);
    let row = dartscheme::wiki::Row { round: 1, session: 1797015600, order: 1, p1: "Joe Cullen".into(), p2: "Tommy Morris".into(), s1: None, s2: None, avg1: None, avg2: None, sets: vec![], bold: 0 };
    dartscheme::wiki::merge(&mut ms, &[row]);
    assert_eq!((ms[0].status, ms[0].s1), (Status::Finished, Some(3)));
}
