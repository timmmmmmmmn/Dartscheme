//! Vast speelschema WK darts 2026/27 (Alexandra Palace, Great Hall).
//! Tijden in UK-tijd = UTC (winter). Bron: officiële loting/speelschema.

use crate::model::{Match, Status};
use chrono::{TimeZone, Utc};

pub struct Session {
    pub start: i64,
    pub rounds: &'static [u8],
}

fn ts(m: u32, d: u32, h: u32, min: u32) -> i64 {
    let y = if m == 1 { 2027 } else { 2026 };
    Utc.with_ymd_and_hms(y, m, d, h, min, 0).unwrap().timestamp()
}

const A: (u32, u32) = (12, 30);
const E: (u32, u32) = (19, 0);

const SESSIONS: &[(u32, u32, (u32, u32), &[u8])] = &[
    (12, 11, E, &[1]),
    (12, 12, A, &[1]),
    (12, 12, E, &[1]),
    (12, 13, A, &[1]),
    (12, 13, E, &[1]),
    (12, 14, E, &[1]),
    (12, 15, A, &[1]),
    (12, 15, E, &[1]),
    (12, 16, A, &[1]),
    (12, 16, E, &[1]),
    (12, 17, A, &[1]),
    (12, 17, E, &[1]),
    (12, 18, A, &[1]),
    (12, 18, E, &[1]),
    (12, 19, A, &[1]),
    (12, 19, E, &[1]),
    (12, 20, A, &[2]),
    (12, 20, E, &[2]),
    (12, 21, A, &[2]),
    (12, 21, E, &[2]),
    (12, 22, A, &[2]),
    (12, 22, E, &[2]),
    (12, 23, A, &[2]),
    (12, 23, E, &[2]),
    (12, 27, A, &[3]),
    (12, 27, E, &[3]),
    (12, 28, A, &[3]),
    (12, 28, E, &[3]),
    (12, 29, A, &[3]),
    (12, 29, E, &[3, 4]),
    (12, 30, A, &[4]),
    (12, 30, E, &[4]),
    (1, 1, A, &[5]),
    (1, 1, E, &[5]),
    (1, 2, (19, 30), &[6]),
    (1, 3, (20, 0), &[7]),
];

pub fn sessions() -> Vec<Session> {
    SESSIONS
        .iter()
        .map(|(m, d, (h, mi), r)| Session { start: ts(*m, *d, *h, *mi), rounds: r })
        .collect()
}

pub const START: (i32, u32, u32) = (2026, 12, 11);

const R1: &[(u32, u32, (u32, u32), [(&str, &str); 4])] = &[
    (12, 11, E, [("Joe Cullen", "Tommy Morris"), ("Max Hopp", "Greg Ritchie"), ("Luke Littler", "Christian Kist"), ("Jeffrey de Graaf", "David Fidler")]),
    (12, 12, A, [("Scott Williams", "Jeffrey de Zwaan"), ("Cameron Menzies", "Jack Drayton"), ("Callan Rydz", "Kaya Baysal"), ("Wessel Nijman", "Jamai van den Herik")]),
    (12, 12, E, [("Maik Kuivenhoven", "Adam Sevada"), ("Niels Zonneveld", "Gary Mawson"), ("James Wade", "Beau Greaves"), ("Gabriel Clemens", "Mal Cuming")]),
    (12, 13, A, [("Ian White", "Kam Weng Cheng"), ("Connor Scutt", "Carl Wilson"), ("Andrew Gilding", "Lok Yin Lee"), ("Chris Dobey", "Cor Dekker")]),
    (12, 13, E, [("Madars Razma", "Paolo Nebrida"), ("Lukas Wenig", "Vicky Pruim"), ("Gian van Veen", "Fred Krueger"), ("Gary Anderson", "Jurjen van der Velde")]),
    (12, 14, E, [("Kim Huybrechts", "Haruki Muramatsu"), ("Rob Cross", "Derek Coulson"), ("Ross Smith", "Rusty-Jake Rodriguez"), ("Michael Smith", "Brody Klinge")]),
    (12, 15, A, [("Justin Hood", "Daniel Larsson"), ("Daryl Gurney", "Andras Borbely"), ("Alan Soutar", "Alexander Merkx"), ("Ryan Searle", "Tom Sykes")]),
    (12, 15, E, [("Cristo Reyes", "Archie Self"), ("James Hurrell", "Charlie Manby"), ("Jonny Clayton", "Joe Hunt"), ("Damon Heta", "Anton Ostlund")]),
    (12, 16, A, [("Sebastian Bialecki", "Christian Perez"), ("Rob Owen", "David Cameron"), ("Kevin Doets", "Dawid Herberg"), ("Josh Rock", "Adam Gawlas")]),
    (12, 16, E, [("Karel Sedlacek", "David Munyua"), ("Raymond van Barneveld", "Gemma Hayter"), ("Luke Humphries", "Owen Bates"), ("Niko Springer", "Tom Bissell")]),
    (12, 17, A, [("Mensur Suljovic", "Stef Kosters"), ("Ritchie Edhouse", "Darius Labanauskas"), ("Dirk van Duijvenbode", "Rudie van Staden"), ("Stephen Bunting", "Motomu Sakai")]),
    (12, 17, E, [("Bradley Brooks", "Paul Krohne"), ("Jermaine Wattimena", "Jesus Salate"), ("Gerwyn Price", "Raymond Smith"), ("Ricky Evans", "Darryl Pilgrim")]),
    (12, 18, A, [("Brendan Dolan", "Ryuta Arihara"), ("Ryan Joyce", "Leon Weber"), ("Peter Wright", "Henry Coates"), ("Martin Schindler", "Mario Vandenbogaerde")]),
    (12, 18, E, [("Mickey Mansell", "Cam Crabtree"), ("Keane Barry", "Fallon Sherrock"), ("Michael van Gerwen", "Jose Marques"), ("William O'Connor", "Lihao Wen")]),
    (12, 19, A, [("Richard Veenstra", "Man Lok Leung"), ("Dave Chisnall", "Lisa Ashton"), ("Krzysztof Ratajski", "Jim Long"), ("Danny Noppert", "Brayden Hall")]),
    (12, 19, E, [("Mike De Decker", "Nitin Kumar"), ("Ricardo Pietreczko", "Daniel Klose"), ("Nathan Aspinall", "Jimmy van Schie"), ("Luke Woodhouse", "Ben Robb")]),
];

pub fn first_round() -> Vec<Match> {
    let mut out = Vec::new();
    let mut n = 0;
    for (m, d, (h, mi), games) in R1 {
        let session = ts(*m, *d, *h, *mi);
        for (i, (a, b)) in games.iter().enumerate() {
            n += 1;
            out.push(Match {
                id: format!("r1-{n:02}"),
                round: 1,
                session,
                order: i as u8 + 1,
                p1: a.to_string(),
                p2: b.to_string(),
                status: Status::Upcoming,
                ..Default::default()
            });
        }
    }
    out
}

/// Sessie waarin een tijdstip valt (start ≤ t < start + 7u)
pub fn session_for(t: i64) -> Option<i64> {
    sessions()
        .into_iter()
        .filter(|s| s.start <= t + 1800 && t < s.start + 7 * 3600)
        .map(|s| s.start)
        .last()
}

pub const PRIZES: &[(&str, &str)] = &[
    ("Winnaar", "£1.000.000"),
    ("Finalist", "£400.000"),
    ("Halve finale", "£200.000"),
    ("Kwartfinale", "£100.000"),
    ("Laatste 16", "£60.000"),
    ("3e ronde", "£35.000"),
    ("2e ronde", "£25.000"),
    ("1e ronde", "£15.000"),
];
