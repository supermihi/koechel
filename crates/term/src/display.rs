//! Display helpers shared by the terminal clients.

use koechel_api::{ArtistRef, Entity, OwnedCopy, PerformanceDetail, PerformanceRecording, PerformanceRow, Pill};

/// Names joined with `sep`.
pub fn names(artists: &[&ArtistRef], sep: &str) -> String {
    artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(sep)
}

/// `artists` minus those that are pills of the query, so as not to repeat
/// what the search field already shows.
pub fn without_pills<'a>(artists: impl IntoIterator<Item = &'a ArtistRef>, pills: &[Pill]) -> Vec<&'a ArtistRef> {
    artists.into_iter().filter(|a| !pills.iter().any(|p| matches!(p, Pill::Artist(id) if *id == a.id))).collect()
}

/// What tells an entity apart from others of the same name: a work's
/// composers (without those that are `pills`), an album's artist credit;
/// empty for artists.
pub fn by(e: &Entity, pills: &[Pill]) -> String {
    match e {
        Entity::Artist(_) => String::new(),
        Entity::Work(w) => names(&without_pills(&w.composers, pills), ", "),
        Entity::Album(a) => a.artist.clone(),
    }
}

/// "Composer: work".
pub fn title(p: &PerformanceRow) -> String {
    let composers = p.composers();
    if composers.is_empty() { p.work.clone() } else { format!("{}: {}", names(&composers, ", "), p.work) }
}

/// The recordings worth listing: none if it is a single one named like
/// the work, which its row already says.
pub fn listed_recordings(d: &PerformanceDetail) -> &[PerformanceRecording] {
    match &d.recordings[..] {
        [r] if r.title == d.summary.work => &[],
        all => all,
    }
}

/// Track positions as consecutive ranges per disc: "5-2–4, 6-1".
pub fn track_ranges(c: &OwnedCopy) -> String {
    let mut ranges: Vec<(i32, i32, i32)> = vec![];
    for t in &c.tracks {
        match ranges.last_mut() {
            Some((disc, _, end)) if *disc == t.disc && *end + 1 == t.position => *end = t.position,
            _ => ranges.push((t.disc, t.position, t.position)),
        }
    }
    ranges
        .iter()
        .map(|(d, a, b)| if a == b { format!("{d}-{a}") } else { format!("{d}-{a}–{b}") })
        .collect::<Vec<_>>()
        .join(", ")
}
