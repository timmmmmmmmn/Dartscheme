#[test]
fn parse_2027_format() {
    let w = "{{hidden begin|expanded=no|title=Friday, 11 December 2026}}\n{| class=\"wikitable\"\n! scope=\"colgroup\" colspan=\"10\" style=\"x\" | Evening session (19:00 GMT)\n|-\n! scope=\"col\" | Match\n|-\n| '''01''' || rowspan=\"4\" | 1 || [[Joe Cullen (darts player)|Joe Cullen]] ||  || [[Tommy Morris]]  ||  ||  ||  ||  || \n|-\n| '''02''' || [[Max Hopp]] || 3–1 || Greg Ritchie || 3–2 || 1–3 ||  ||  || \n|}";
    let rows = dartscheme::wiki::parse(w);
    for r in &rows { eprintln!("{:?}", r); }
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].p1, "Joe Cullen");
    assert_eq!(rows[0].round, 1);
    assert_eq!(rows[1].s1, Some(3));
    assert_eq!(rows[1].sets.len(), 2);
    assert_eq!(rows[0].session, 1797015600);
}

#[test]
fn parse_schedule() {
    let w = r#"{{hidden begin|expanded=yes|titlestyle=text-align:center;|title=Saturday, 20 December}}
{| class="wikitable" style="text-align: center;"
|+ '''Afternoon session (12:30 [[Greenwich Mean Time|GMT]])'''
! width="2%" | Match no.
|-
|- style=text-align:center;
| 65 || rowspan=4| 2|| '''[[Ryan Searle (darts player)|Ryan Searle]]''' 98.67 || {{dart score|3|0}} || [[Brendan Dolan]] 88.45 || {{dart score|3|1}} || {{dart score|3|0}} || {{dart score|3|1}} || colspan=2{{n/a}}
|- style=text-align:center;
| 66 || '''[[Andreas Harrysson]]''' 88.06 || {{dart score|3|0}} || Motomu Sakai 88.29 || {{dart score|3|2}} || {{dart score|3|1}} || {{dart score|3|2}} || colspan=2{{n/a}} 
|- style=text-align:center;
| 67 || [[Dirk van Duijvenbode]] 92.67 || {{dart score|1|1}} || [[James Hurrell]] 92.83 || {{dart score|3|1}} || {{dart score|0|3}} || {{dart score|1|2}}
|- style=text-align:center;
| 68 || [[Dave Chisnall]] || v || [[Ricardo Pietreczko]] || ||
|}
{| class="wikitable"
|+ '''Evening session (19:00 [[Greenwich Mean Time|GMT]])'''
|- style=text-align:center;
| 127 || F || [[Luke Littler]] 106.02 || {{dart score|7|1}} || [[Gian van Veen]] 99.94 ||
|}"#;
    let rows = dartscheme::wiki::parse(w);
    for r in &rows { eprintln!("{:?}", r); }
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0].p1, "Ryan Searle");
    assert_eq!(rows[0].avg1.as_deref(), Some("98.67"));
    assert_eq!(rows[1].p2, "Motomu Sakai");
    assert_eq!(rows[2].round, 2);
    assert_eq!(rows[3].s1, None);
    assert_eq!(rows[4].round, 7);
    let mut ms = vec![];
    dartscheme::wiki::merge(&mut ms, &rows);
    assert_eq!(ms[2].status, dartscheme::model::Status::Upcoming);
    assert_eq!(ms[2].s1, None);
    assert_eq!(ms[0].status, dartscheme::model::Status::Finished);
}

#[test]
fn parse_pdcflag() {
    let w = r#"{{hidden begin|expanded=yes|title=Friday, 11 December 2026}}
{| class="wikitable"
|+ '''Evening session (19:00 [[Greenwich Mean Time|GMT]])'''
|-
| '''01''' || rowspan="4" | 1 || {{PDCFlag|Joe Cullen|avg=96.96|b=1}} || {{dart score|3|1}} || {{PDCFlag|Tommy Morris|avg=91.54}} || {{dart score|3|2}} || {{dart score|3|0}} || {{dart score|1|3}} || {{dart score|3|0}} || {{n/a}}
|-
| '''02''' || '{{PDCFlag|Max Hopp||avg= 97.73|b=1}} || {{dart score|3|2}} || {{PDCFlag|Greg Ritchie|avg=93.94|flag=SCO}} || {{dart score|1|3}}
|-
| '''03''' || {{PDCFlag|Gary Anderson|avg=}} ||  || {{PDCFlag|Michael Smith|avg=}} || || || || ||
|}"#;
    let rows = dartscheme::wiki::parse(w);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].p1, "Joe Cullen");
    assert_eq!(rows[0].avg1.as_deref(), Some("96.96"));
    assert_eq!(rows[0].bold, 1);
    assert_eq!(rows[0].s1, Some(3));
    assert_eq!(rows[1].p1, "Max Hopp");
    assert_eq!(rows[1].avg1.as_deref(), Some("97.73"));
    assert_eq!(rows[1].p2, "Greg Ritchie");
    assert_eq!(rows[2].p2, "Michael Smith");
    assert_eq!(rows[2].s1, None);
    let mut ms = vec![];
    dartscheme::wiki::merge(&mut ms, &rows);
    assert_eq!(ms[0].status, dartscheme::model::Status::Finished);
    assert_eq!(ms[0].winner, 1);
    assert_eq!(ms[2].status, dartscheme::model::Status::Upcoming);
}

#[test]
fn bracket_result() {
    let w = r#"{{hidden begin|expanded=yes|title=Sunday, 20 December 2026}}
{| class="wikitable"
|+ '''Afternoon session (12:30 [[Greenwich Mean Time|GMT]])'''
|-
| '''67''' || rowspan="4" | 2 || {{PDCFlag|Jack Drayton|avg=99.12}} ||  || {{PDCFlag|Jeffrey de Graaf|avg=91.79}} ||  ||  ||  ||  || 
|}
==Draw==
===First quarter===
====Section 2====
{{#invoke:bracket|16TeamBracket
| RD2-seed03 = Q
| RD2-team03 = {{PDCFlag|Jack Drayton|avg=99.12}}
| RD2-score03= 3
| RD2-seed04 = &nbsp;
| RD2-team04 = {{PDCFlag|Jeffrey de Graaf|avg=91.79}}
| RD2-score04= 2
| RD3-team01 = {{PDCFlag||avg=}}
| RD3-team02 = {{PDCFlag|Jack Drayton|avg=}}
}}"#;
    let mut rows = dartscheme::wiki::parse(w);
    rows.extend(dartscheme::wiki::parse_bracket(w));
    let mut ms = vec![];
    dartscheme::wiki::merge(&mut ms, &rows);
    assert_eq!(ms.len(), 1);
    assert_eq!(ms[0].status, dartscheme::model::Status::Finished);
    assert_eq!((ms[0].s1, ms[0].s2, ms[0].winner), (Some(3), Some(2), 1));
    assert_eq!(ms[0].avg1.as_deref(), Some("99.12"));
}
