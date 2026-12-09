use crate::model::NewsItem;

const FEEDS: &[&str] = &[
    "https://news.google.com/rss/search?q=%22WK+darts%22+when:7d&hl=nl&gl=NL&ceid=NL:nl",
    "https://news.google.com/rss/search?q=%22World+Darts+Championship%22+when:3d&hl=en-GB&gl=GB&ceid=GB:en",
];

pub fn fetch(a: &ureq::Agent) -> Result<Vec<NewsItem>, String> {
    let mut items = Vec::new();
    let mut err = None;
    for url in FEEDS {
        match a.get(url).call() {
            Ok(r) => match r.into_string() {
                Ok(body) => items.extend(parse(&body)),
                Err(e) => err = Some(e.to_string()),
            },
            Err(e) => err = Some(e.to_string()),
        }
    }
    if items.is_empty() {
        if let Some(e) = err {
            return Err(e);
        }
    }
    items.sort_by(|a, b| b.ts.cmp(&a.ts));
    let mut seen = std::collections::HashSet::new();
    items.retain(|i| seen.insert(i.title.to_lowercase()));
    items.truncate(60);
    Ok(items)
}

fn parse(xml: &str) -> Vec<NewsItem> {
    let Ok(doc) = roxmltree::Document::parse(xml) else { return vec![] };
    doc.descendants()
        .filter(|n| n.has_tag_name("item"))
        .filter_map(|it| {
            let child = |name: &str| {
                it.children()
                    .find(|c| c.has_tag_name(name))
                    .and_then(|c| c.text())
                    .unwrap_or("")
                    .trim()
                    .to_string()
            };
            let mut title = child("title");
            let source = child("source");
            let link = child("link");
            if title.is_empty() || link.is_empty() {
                return None;
            }
            if !source.is_empty() {
                if let Some(t) = title.strip_suffix(&format!(" - {source}")) {
                    title = t.to_string();
                }
            }
            let ts = chrono::DateTime::parse_from_rfc2822(&child("pubDate"))
                .map(|d| d.timestamp())
                .unwrap_or(0);
            Some(NewsItem { title, source, link, ts })
        })
        .collect()
}
