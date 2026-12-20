//! The TUI (decision D27) driven by key events against an in-process
//! server on the `reference` instance, rendered to a test backend. Asserts the
//! keyboard model and what is on screen, not layout details.

use std::sync::OnceLock;
use std::time::Instant;

use koechel_api::client::Client;
use koechel_term::outline::{Item, Line};
use koechel_api::{GroupKey, Pill, Query, RecordingRow};
use koechel_term::tui::app::{App, Focus, SUGGEST_DELAY};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

const RACHMANINOV: &str = "44b16e44-da77-4580-b851-0d765904573e";
const RACH_PC3: &str = "21b5596b-5b70-320c-bf3f-c7285f770783";
const BEATLES: &str = "b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d";
const ARGERICH: &str = "3bb8b89e-5700-4d7a-aa0b-d48f8706831d";

fn client() -> Client {
    static URL: OnceLock<String> = OnceLock::new();
    Client::new(URL.get_or_init(|| acceptance::serve_reference("reference-tui-test")))
}

fn app() -> App {
    App::new(client())
}

fn key(app: &mut App, code: KeyCode) {
    app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn ctrl(app: &mut App, c: char) {
    app.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
}

fn type_text(app: &mut App, text: &str) {
    text.chars().for_each(|c| key(app, KeyCode::Char(c)));
}

/// A typing pause: the suggestion list opens.
fn pause(app: &mut App) {
    app.tick(Instant::now() + SUGGEST_DELAY);
}

/// Pause, move the suggestion cursor to `pill` and pick it with Enter.
fn pick(app: &mut App, pill: Pill) {
    pause(app);
    let i = app.suggestions.iter().position(|s| s.entity.pill() == pill).unwrap_or_else(|| panic!("{pill} not suggested: {:?}", app.suggestions));
    for _ in 0..i {
        key(app, KeyCode::Down);
    }
    key(app, KeyCode::Enter);
}

/// Move the cursor to the first line satisfying `f`.
fn select_line(app: &mut App, f: impl Fn(&Line) -> bool) {
    key(app, KeyCode::Home);
    while !f(app.selected().expect("a line")) {
        let before = app.row_index;
        key(app, KeyCode::Down);
        assert_ne!(app.row_index, before, "line listed");
    }
}

/// Move the row cursor to the first recording satisfying `f`.
fn select_row(app: &mut App, f: impl Fn(&RecordingRow) -> bool) {
    select_line(app, |l| matches!(&l.item, Item::Result(r) if f(&r.row)));
}

fn screen(app: &App) -> String {
    screen_of(app, 40)
}

fn screen_of(app: &App, height: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(160, height)).unwrap();
    t.draw(|f| koechel_term::tui::ui::draw(app, f)).unwrap();
    let buf = t.backend().buffer();
    (0..buf.area.height)
        .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn wp_all_by_keyboard() {
    let mut app = app();
    assert_eq!(app.focus, Focus::Search);

    type_text(&mut app, "rachma");
    assert!(app.suggestions.is_empty(), "no suggestion list before a typing pause");
    pause(&mut app);
    assert!(screen(&app).contains("Sergei Rachmaninow"), "suggestion popup:\n{}", screen(&app));
    pick(&mut app, Pill::Artist(RACHMANINOV.into()));
    assert_eq!(app.text, "", "picking clears the text");
    let all_rach = app.lines.len();
    assert!(all_rach > 2);

    type_text(&mut app, "concerto");
    pick(&mut app, Pill::Work(RACH_PC3.into()));
    assert_eq!(app.pills.len(), 2);
    assert_eq!(app.lines.len(), 2, "the two owned PC3 recordings update live");
    let s = screen(&app);
    assert!(s.contains("Sergei Rachmaninow") && s.contains("Argerich") && s.contains("Gilels"), "{s}");

    // Into the result list, show the Argerich row's track list in place.
    key(&mut app, KeyCode::Tab);
    assert_eq!(app.focus, Focus::Results);
    select_row(&mut app, |p| p.performers().iter().any(|n| n.name.contains("Argerich")));
    key(&mut app, KeyCode::Right);
    let k = app.selected().unwrap().path.clone();
    assert!(app.expanded.contains(&k));
    let s = screen(&app);
    assert_eq!(s.to_lowercase().matches("allegro ma non tanto").count(), 1, "the first movement, once:\n{s}");
    let albums = app.selected().unwrap().albums(&app.pill_list(), true).unwrap_or_default();
    assert!(albums.contains("Klavier Kaiser") && albums.contains("Rachmaninoff 3"), "the line names both albums when selected: {albums}");

    key(&mut app, KeyCode::Left);
    assert!(!app.expanded.contains(&k));
    assert!(!screen(&app).to_lowercase().contains("allegro ma non tanto"));

    // Back to the search field; Backspace in the empty field drops the last pill.
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.focus, Focus::Search);
    key(&mut app, KeyCode::Backspace);
    assert_eq!(app.pills.len(), 1);
    assert_eq!(app.lines.len(), all_rach);
}

#[test]
fn rows_show_composers_but_not_the_pill_artist() {
    let mut app = app();
    type_text(&mut app, "argerich");
    pause(&mut app);
    let argerich = app.suggestions.first().expect("Argerich suggested").entity.pill();
    pick(&mut app, argerich);
    let s = screen(&app);
    let results = &s[s.find("Results").unwrap()..];
    assert!(results.contains("Sergei Rachmaninow: ") && results.contains("Maurice Ravel: "), "{s}");
    let recordings = || results.lines().filter(|l| l.contains("rec  "));
    assert!(recordings().count() > 0, "{s}");
    assert!(!recordings().any(|l| l.contains("Argerich")), "the pill is not repeated in the rows:\n{s}");
}

#[test]
fn pop_alb_by_keyboard() {
    let mut app = app();
    type_text(&mut app, "beat");
    pick(&mut app, Pill::Artist(BEATLES.into()));
    key(&mut app, KeyCode::Down); // no suggestion list open: into the results
    assert_eq!(app.focus, Focus::Results);
    select_line(&mut app, |l| is_album(l, "Abbey Road"));
    assert!(!screen(&app).contains("Come Together"), "{}", screen(&app));
    key(&mut app, KeyCode::Enter);
    let s = screen(&app);
    assert!(s.contains("Come Together") && !s.contains(" 1-1 "), "the album opens to its songs, no tracklist:\n{s}");
}

#[test]
fn free_text_filters_the_results_as_typed() {
    let mut app = app();
    type_text(&mut app, "beat");
    pick(&mut app, Pill::Artist(BEATLES.into()));
    let all = app.results.counts.recordings;
    type_text(&mut app, "abbey");
    let abbey = app.results.counts.recordings;
    assert!(abbey > 0 && abbey < all, "typing filters without a pause");

    // Clearing the field drops the free text.
    ctrl(&mut app, 'u');
    assert_eq!(app.results.counts.recordings, all);
}

#[test]
fn wp_one_by_keyboard() {
    let mut app = app();
    type_text(&mut app, "rach 3 arge");
    assert!(!app.lines.is_empty());
    let rows: Vec<String> = app.lines.iter().map(|l| l.path.clone()).collect();
    pick(&mut app, Pill::Artist(ARGERICH.into()));
    assert_eq!(app.text, "rach 3 ", "the other words stay, ready for the next one");
    assert_eq!(app.lines.iter().map(|l| l.path.clone()).collect::<Vec<_>>(), rows, "the same result list");
}

#[test]
fn initial_pills_are_named_and_applied() {
    let rach = Pill::Artist(RACHMANINOV.into());
    let unknown = Pill::Work("no-such-work".into());
    let mut app = App::with_query(client(), Query { pills: vec![rach.clone()], ..Query::default() }).unwrap();
    assert_eq!(app.pills.len(), 1);
    assert!(app.pills[0].1.contains("Rachmanin"), "{:?}", app.pills);
    assert!(screen(&app).contains(&app.pills[0].1), "{}", screen(&app));
    let with_pill = app.lines.len();
    assert!(with_pill > 0 && with_pill < self::app().lines.len());
    key(&mut app, KeyCode::Backspace);
    assert!(app.pills.is_empty(), "an initial pill drops like a picked one");

    let app = App::with_query(client(), Query { pills: vec![rach, unknown.clone()], ..Query::default() }).unwrap();
    assert_eq!(app.pills[1].1, unknown.to_string());
    assert!(app.lines.is_empty(), "an unknown pill matches nothing");
}

/// Details taller than the result list scroll: the Diabelli Variations
/// have 34 tracks.
#[test]
fn details_taller_than_the_screen_scroll() {
    let small = |app: &App| screen_of(app, 20);
    let mut app = app();
    type_text(&mut app, "diabelli");
    key(&mut app, KeyCode::Tab);
    select_row(&mut app, |p| p.work.contains("Diabelli"));
    let row = app.row_index;
    key(&mut app, KeyCode::Enter);
    let s = small(&app);
    assert!(s.contains("Diabelli") && s.contains("Tema. Vivace"), "the row and its first tracks:\n{s}");

    // Down reaches the end of the details before the next line is selected.
    for _ in 0..100 {
        if small(&app).contains("Var. XXXIII") {
            break;
        }
        key(&mut app, KeyCode::Down);
        assert_eq!(app.row_index, row, "still within the row");
    }
    assert!(small(&app).contains("Var. XXXIII"), "{}", small(&app));

    // Page up leads back to its first line, without leaving the row.
    for _ in 0..100 {
        if small(&app).contains("Diabelli") {
            break;
        }
        key(&mut app, KeyCode::PageUp);
        assert_eq!(app.row_index, row);
    }
    assert!(small(&app).contains("Tema. Vivace"), "{}", small(&app));

    // Hiding the details from the middle shows the row again.
    key(&mut app, KeyCode::PageDown);
    key(&mut app, KeyCode::Left);
    let s = small(&app);
    assert!(s.contains("Diabelli") && !s.contains("•"), "{s}");
}

fn with_pill(pill: Pill) -> App {
    App::with_query(client(), Query { pills: vec![pill], ..Query::default() }).unwrap()
}

fn group_by(app: &mut App, keys: &str) {
    ctrl(app, 'g');
    type_text(app, keys);
    key(app, KeyCode::Enter);
}

fn is_album(l: &Line, title: &str) -> bool {
    matches!(&l.item, Item::Group(h) if h.album().is_some_and(|a| a.title.contains(title)))
}

#[test]
fn alb_artist_by_keyboard() {
    let mut app = with_pill(Pill::Artist(ARGERICH.into()));
    group_by(&mut app, "a");
    assert_eq!(app.grouping, [GroupKey::Album]);
    let s = screen(&app);
    assert!(s.contains("by album") && s.contains("contains 3 of 87"), "{s}");
    assert!(app.lines.iter().all(|l| matches!(l.item, Item::Group(_) | Item::Divider(None))), "groups start closed:\n{s}");
    assert!(s.find("── indirect results") < s.find("Klavier Kaiser"), "the box comes last, set apart:\n{s}");

    key(&mut app, KeyCode::Tab);
    select_line(&mut app, |l| is_album(l, "Klavier Kaiser"));
    let closed = app.lines.len();
    key(&mut app, KeyCode::Right);
    assert_eq!(app.lines.len(), closed + 3, "its matches:\n{}", screen(&app));
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Left);
    assert!(is_album(app.selected().unwrap(), "Klavier Kaiser"), "to the parent");
    key(&mut app, KeyCode::Left);
    assert_eq!(app.lines.len(), closed);

    // An album has no details: Enter opens it, like any group.
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.lines.len(), closed + 3);
}

#[test]
fn pop_alb_grouped_by_album() {
    let mut app = with_pill(Pill::Artist(BEATLES.into()));
    group_by(&mut app, "a");
    let s = screen(&app);
    assert!(s.contains("contains 1 of 12"), "{s}");
    assert!(app.lines.iter().map(Line::indirect).is_sorted(), "the compilation is last:\n{s}");
    key(&mut app, KeyCode::Tab);
    select_line(&mut app, |l| is_album(l, "Abbey Road"));
    key(&mut app, KeyCode::Right);
    key(&mut app, KeyCode::Down);
    let first = app.selected().unwrap();
    assert!(matches!(&first.item, Item::Result(r) if r.row.work == "Come Together"), "{first:?}");
}

#[test]
fn artist_composer_by_keyboard() {
    let mut app = with_pill(Pill::Artist(ARGERICH.into()));
    group_by(&mut app, "c");
    let s = screen(&app);
    assert!(s.contains("Sergei Rachmaninow") && s.contains("Chopin") && s.contains("1 recording"), "{s}");
}

#[test]
fn works_composer_by_keyboard() {
    let mut app = with_pill(Pill::Artist(RACHMANINOV.into()));
    group_by(&mut app, "w");
    assert!(screen(&app).contains("2 recordings"), "{}", screen(&app));
    key(&mut app, KeyCode::Tab);
    select_line(&mut app, |l| l.entity() == Some(Pill::Work(RACH_PC3.into()).key()));
    key(&mut app, KeyCode::Enter);
    let s = screen(&app);
    assert!(s.contains("Argerich") && s.contains("Gilels"), "{s}");
    assert_eq!(s.matches("Konzert für Klavier und Orchester Nr. 3").count(), 1, "rows do not repeat their work:\n{s}");
}

#[test]
fn the_grouping_popup_replaces_nests_and_reverts() {
    let mut app = with_pill(Pill::Artist(ARGERICH.into()));
    group_by(&mut app, "a");
    group_by(&mut app, "cwc");
    assert_eq!(app.grouping, [GroupKey::Composer, GroupKey::Work]);
    assert!(screen(&app).contains("composer › work"), "{}", screen(&app));
    ctrl(&mut app, 'g');
    type_text(&mut app, "p");
    assert_eq!(app.grouping, [GroupKey::Performer], "applied live");
    assert!(screen(&app).contains("no other performer"), "{}", screen(&app));
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.grouping, [GroupKey::Composer, GroupKey::Work]);
    group_by(&mut app, "n");
    assert!(app.grouping.is_empty() && app.text.is_empty());
}

#[test]
fn changing_the_grouping_keeps_the_selected_entity() {
    let mut app = with_pill(Pill::Artist(ARGERICH.into()));
    key(&mut app, KeyCode::Tab);
    select_row(&mut app, |p| p.work.contains("Scherzo"));
    let selected = app.selected().unwrap().entity();
    for keys in ["a", "cw", "p", "n"] {
        group_by(&mut app, keys);
        assert_eq!(app.selected().unwrap().entity(), selected, "by {keys}:\n{}", screen(&app));
    }
}

#[test]
fn indirect_results_name_the_album_unless_they_are_in_it() {
    let mut app = app();
    type_text(&mut app, "octopus abbey");
    assert!(screen(&app).contains("via album Abbey Road"), "{}", screen(&app));
    group_by(&mut app, "a");
    let s = screen(&app);
    assert!(s.contains("contains 1 of 17") && s.contains("Octopus") && !s.contains("via album"), "a single group is open:\n{s}");
}

/// An excerpt of one track has a track list, which names its part; a song
/// of one track has none (D53).
#[test]
fn a_track_list_wherever_it_says_more() {
    let mendelssohn = Pill::Artist("0e85eb79-1c05-44ba-827c-7b259a3d941a".into());
    let mut app = with_pill(mendelssohn);
    assert!(app.lines.iter().all(|l| l.tracklist().is_some()), "all six Songs Without Words, op. 53 of one track too:\n{}", screen(&app));
    key(&mut app, KeyCode::Tab);
    select_row(&mut app, |p| p.work.contains("op. 53"));
    key(&mut app, KeyCode::Enter);
    assert!(screen(&app).contains("• Song Without Words in A minor, Op. 53 No. 5"), "{}", screen(&app));
}

/// Indirect results look like direct ones, set apart by a divider after them.
#[test]
fn indirect_results_follow_a_divider() {
    let mut app = app();
    type_text(&mut app, "concerto 3 kondrashin");
    let s = screen(&app);
    let (direct, indirect) = s.split_once("── indirect results").unwrap_or_else(|| panic!("a divider:\n{s}"));
    assert!(direct.contains("Konzert für Klavier und Orchester Nr. 3"), "{s}");
    assert!(indirect.contains("Tschaikowski"), "{s}");
    assert!(app.lines.iter().map(Line::indirect).is_sorted());
}

/// POP-SNG: a song is one line with nothing below it; its details hang off
/// POP-SNG: a song is one line: its album and side performers are on it,
/// and a single track has no track list to show (D53).
#[test]
fn pop_sng_a_song_is_one_line() {
    let mut app = app();
    type_text(&mut app, "maxwel");
    assert_eq!(app.lines.len(), 1);
    let s = screen(&app);
    assert!(s.contains("Silver Hammer") && s.contains("on Abbey Road"), "its album:\n{s}");
    assert!(s.contains("with 1 other") || s.contains("with George Martin"), "its side performer, named or counted:\n{s}");
    assert!(!s.contains("▸") && !s.contains("≡"), "nothing to open or expand:\n{s}");
    key(&mut app, KeyCode::Tab);
    let s = screen(&app);
    assert!(s.contains("with George Martin") && !s.contains("with 1 other"), "named when selected:\n{s}");
    key(&mut app, KeyCode::Enter);
    assert_eq!(screen(&app), s, "Enter shows nothing more");
}

/// GROUP-LEAN: a narrow search under many keys is one line, the header with
/// its only recording, and says each name once.
#[test]
fn group_lean_by_keyboard() {
    let mut app = app();
    type_text(&mut app, "maxwell");
    group_by(&mut app, "awc");
    assert_eq!(app.grouping, [GroupKey::Album, GroupKey::Work, GroupKey::Composer]);
    let s = screen(&app);
    assert_eq!(app.lines.len(), 1, "one header with its row:\n{s}");
    for name in ["Abbey Road", "The Beatles", "Silver Hammer", "John Lennon", "1969"] {
        assert_eq!(s.matches(name).count(), 1, "{name} once:\n{s}");
    }
    key(&mut app, KeyCode::Tab);
    select_row(&mut app, |_| true);
    let s = screen(&app);
    assert_eq!(s.matches("Abbey Road").count(), 1, "{s}");
    assert_eq!(s.matches("Silver Hammer").count(), 1, "{s}");
}

/// The cursor passes every line in both directions, but stops on no divider.
#[test]
fn the_cursor_skips_dividers() {
    let mut app = with_pill(Pill::Artist(ARGERICH.into()));
    group_by(&mut app, "p");
    let stops = app.lines.iter().filter(|l| l.entity().is_some()).count();
    assert!(stops < app.lines.len(), "there is a divider");
    key(&mut app, KeyCode::Tab);
    for code in [KeyCode::Down, KeyCode::Up] {
        for _ in 1..stops {
            let before = app.row_index;
            key(&mut app, code);
            assert!(app.row_index != before && app.selected().unwrap().entity().is_some());
        }
    }
    assert_eq!(app.row_index, 0);
}
