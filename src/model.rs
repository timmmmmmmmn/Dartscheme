use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Status {
    #[default]
    Upcoming,
    Live,
    Finished,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Match {
    pub id: String,
    pub round: u8,
    /// Start van de sessie (UTC, seconden)
    pub session: i64,
    /// Volgorde binnen de sessie (1-based), 0 = onbekend
    pub order: u8,
    pub p1: String,
    pub p2: String,
    pub s1: Option<u8>,
    pub s2: Option<u8>,
    pub l1: Option<u8>,
    pub l2: Option<u8>,
    pub status: Status,
    pub winner: u8,
    #[serde(default)]
    pub sofa_id: Option<i64>,
    pub start: Option<i64>,
    #[serde(default)]
    pub avg1: Option<String>,
    #[serde(default)]
    pub avg2: Option<String>,
    #[serde(default)]
    pub sets: Vec<(u8, u8)>,
    /// Geplande aanvangstijd volgens de live-score-dienst (UTC)
    #[serde(default)]
    pub eta: Option<i64>,
    #[serde(default)]
    pub t180: Option<(u32, u32)>,
    #[serde(default)]
    pub co: Option<(String, String)>,
    #[serde(default)]
    pub hi_co: Option<(u32, u32)>,
}

impl Match {
    pub fn key(&self) -> String {
        pair_key(&self.p1, &self.p2)
    }
    pub fn has(&self, player: &str) -> bool {
        same_player(&self.p1, player) || same_player(&self.p2, player)
    }
    /// Geschatte starttijd (UTC)
    pub fn estimate(&self) -> i64 {
        if self.status != Status::Upcoming {
            return self.start.unwrap_or(self.session);
        }
        if let Some(e) = self.eta {
            if e >= self.session {
                return e;
            }
        }
        let per = match self.round {
            1 | 2 => 60,
            3 | 4 => 70,
            5 => 90,
            _ => 110,
        };
        self.session + (self.order.max(1) as i64 - 1) * per * 60
    }
}

pub fn round_name(r: u8) -> &'static str {
    match r {
        1 => "1e ronde",
        2 => "2e ronde",
        3 => "3e ronde",
        4 => "Laatste 16",
        5 => "Kwartfinale",
        6 => "Halve finale",
        7 => "Finale",
        _ => "WK",
    }
}

pub fn best_of(r: u8) -> u8 {
    match r {
        1 | 2 => 5,
        3 | 4 => 7,
        5 => 9,
        6 => 11,
        _ => 13,
    }
}

pub fn fold(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let c = match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' | 'Á' | 'Ä' => 'a',
            'é' | 'è' | 'ë' | 'ê' | 'É' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'ø' | 'Ö' => 'o',
            'ú' | 'ù' | 'ü' | 'û' | 'Ü' => 'u',
            'ç' | 'č' | 'ć' => 'c',
            'ł' => 'l',
            'ñ' | 'ń' => 'n',
            'š' | 'ś' => 's',
            'ž' | 'ź' | 'ż' => 'z',
            'ý' => 'y',
            'ř' => 'r',
            c => c,
        };
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else {
            out.push(' ');
        }
    }
    out
}

/// (initiaal, achternaam-laatste-woord)
fn parts(name: &str) -> (char, String) {
    let f = fold(name);
    let toks: Vec<&str> = f.split_whitespace().collect();
    if toks.is_empty() {
        return (' ', String::new());
    }
    // Formaat "Littler L." → laatste token is initiaal
    if toks.len() >= 2 && toks[toks.len() - 1].len() == 1 {
        let ini = toks[toks.len() - 1].chars().next().unwrap();
        return (ini, toks[toks.len() - 2].to_string());
    }
    let ini = toks[0].chars().next().unwrap_or(' ');
    (ini, toks[toks.len() - 1].to_string())
}

pub fn same_player(a: &str, b: &str) -> bool {
    if fold(a).split_whitespace().eq(fold(b).split_whitespace()) {
        return true;
    }
    let (ia, la) = parts(a);
    let (ib, lb) = parts(b);
    !la.is_empty() && la == lb && ia == ib
}

pub fn player_key(name: &str) -> String {
    let (i, l) = parts(name);
    format!("{i}.{l}")
}

pub fn pair_key(a: &str, b: &str) -> String {
    let mut v = [player_key(a), player_key(b)];
    v.sort();
    format!("{}|{}", v[0], v[1])
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewsItem {
    pub title: String,
    pub source: String,
    pub link: String,
    pub ts: i64,
}
