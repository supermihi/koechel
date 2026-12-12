//! `kv repl`: an interactive session over the HTTP API (D27). The session holds
//! the selection state (pills, the search field's text) and
//! the last suggestion and result lists, so walkthroughs need no copy-pasted
//! MBIDs: `rachma` → `1` (pick) → `concerto` → `1` → `expand 2`.
//!
//! A typed line is the search field's whole text: its words are free-text
//! words (D29), so it prints the result count and the
//! suggestions completing its trailing words. Picking one replaces the words
//! it matched; the other words stay free text (`rach 3 arge` → pick Argerich
//! → text `rach 3`).

use std::io::IsTerminal;

use anyhow::Result;
use rustyline::DefaultEditor;
use rustyline::error::ReadlineError;

use koechel_api::client::Client;
use koechel_api::outline::{Header, Item, Known, Line, count, grouping_name};
use koechel_api::{GroupKey, Pill, Query, Results, Row, Suggestion, names};

/// Result lines (headers and rows) listed by default.
const MAX_ROWS: usize = 20;

const HELP: [(&str, &str); 11] = [
    ("[s | suggest] <text>", "set the free text, show suggestions (the default command; `s 30` for a number)"),
    ("<n>", "act on item n of the last list: pick a suggestion / expand a row"),
    ("pick <n>", "turn suggestion n into a pill (shows results)"),
    ("x [<n>]", "remove pill n (default: the last one)"),
    ("clear", "remove all pills and the free text"),
    ("text [<text>]", "set / clear the free text, show results"),
    ("r | <enter>", "show results (`r all`: without the cap of 20 lines)"),
    ("group [a|w|c|p …]", "group by album, work, composer, performer, outermost first; without keys: not at all"),
    ("direct", "hide / show indirect results"),
    ("e <n> | expand <n>", "expand result n: a performance or album"),
    ("q | quit | Ctrl-D", "leave;  `help` / `?` shows this"),
];

fn help(c: &Colors) {
    let width = HELP.iter().map(|(cmd, _)| cmd.chars().count()).max().unwrap_or(0);
    for (cmd, desc) in HELP {
        let pad = " ".repeat(width - cmd.chars().count());
        println!("  {}{pad}  {desc}", c.bold(cmd));
    }
}

pub fn run(client: Client, initial: Query) -> Result<()> {
    let mut s = Session::new(client, initial)?;
    let mut editor = DefaultEditor::new()?;
    println!("{}", s.c.dim("Köchel session. `help` lists commands."));
    s.status();
    loop {
        let line = match editor.readline("kv› ") {
            Ok(line) => line,
            Err(ReadlineError::Interrupted | ReadlineError::Eof) => break,
            Err(e) => return Err(e.into()),
        };
        let line = line.trim();
        if !line.is_empty() {
            let _ = editor.add_history_entry(line);
        }
        match s.handle(line) {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) => println!("{}", s.c.red(&format!("error: {e:#}"))),
        }
    }
    Ok(())
}

struct Session {
    client: Client,
    pills: Vec<(Pill, String)>,
    /// The search field's text.
    text: Option<String>,
    hide_indirect: bool,
    suggestions: Vec<Suggestion>,
    grouping: Vec<GroupKey>,
    results: Results,
    /// The numbered lines of the results: headers and rows.
    lines: Vec<Line>,
    c: Colors,
}

impl Session {
    fn new(client: Client, q: Query) -> Result<Self> {
        let mut pills = vec![];
        for p in q.pills {
            let name = client.pill_name(&p)?.unwrap_or_else(|| p.to_string());
            pills.push((p, name));
        }
        Ok(Self {
            client,
            pills,
            text: q.text,
            hide_indirect: q.hide_indirect,
            suggestions: vec![],
            grouping: q.grouping,
            results: Results { nodes: vec![], hidden: 0 },
            lines: vec![],
            c: Colors::detect(),
        })
    }

    fn query(&self) -> Query {
        Query {
            pills: self.pills.iter().map(|(p, _)| p.clone()).collect(),
            text: self.text.clone(),
            grouping: self.grouping.clone(),
            hide_indirect: self.hide_indirect,
        }
    }

    fn refresh(&mut self) -> Result<()> {
        self.results = self.client.results(&self.query())?;
        let lines = self.results.outline(&self.grouping, &self.query().pills, |_| true);
        self.lines = lines.into_iter().filter(|l| l.entity().is_some()).collect();
        Ok(())
    }

    /// Handle one input line; `false` ends the session.
    fn handle(&mut self, line: &str) -> Result<bool> {
        let (cmd, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        let num = rest.parse::<usize>().ok();
        match (cmd, num) {
            ("quit" | "q" | "exit", _) if rest.is_empty() => return Ok(false),
            ("help" | "?", _) if rest.is_empty() => help(&self.c),
            ("" | "r" | "results", _) if rest.is_empty() => self.show_results()?,
            ("r" | "results", _) if rest == "all" => self.list_results(usize::MAX)?,
            // A bare number refers to the list printed last (D19).
            (_, _) if rest.is_empty() && cmd.parse::<usize>().is_ok() => {
                let n = cmd.parse()?;
                if self.suggestions.is_empty() { self.expand(n)? } else { self.pick(n)? }
            }
            ("suggest" | "s", _) if !rest.is_empty() => self.suggest(rest)?,
            ("pick" | "p", Some(n)) => self.pick(n)?,
            ("group", _) if parse_grouping(rest).is_some() => {
                self.grouping = parse_grouping(rest).unwrap_or_default();
                self.show_results()?;
            }
            ("direct", _) if rest.is_empty() => {
                self.hide_indirect = !self.hide_indirect;
                self.show_results()?;
            }
            ("expand" | "e", Some(n)) => self.expand(n)?,
            ("drop" | "x", Some(n)) => self.drop_pill(Some(n))?,
            ("drop" | "x", None) if rest.is_empty() => self.drop_pill(None)?,
            ("clear", None) if rest.is_empty() => {
                self.pills.clear();
                self.text = None;
                self.show_results()?;
            }
            ("text" | "term", _) => {
                self.text = (!rest.is_empty()).then(|| rest.to_string());
                self.show_results()?;
            }
            _ => self.suggest(line)?,
        }
        Ok(true)
    }

    fn status(&self) {
        let mut line = String::new();
        if !self.pills.is_empty() {
            line.push_str(&self.c.dim("pills:"));
            for (i, (p, name)) in self.pills.iter().enumerate() {
                line.push_str(&format!(" {}", self.c.pill(&format!("{} {} ×{}", kind(p), name, i + 1))));
            }
        }
        if let Some(t) = &self.text {
            line.push_str(&format!("{}{} {}", if line.is_empty() { "" } else { "  " }, self.c.dim("text:"), self.c.bold(&format!("\"{t}\""))));
        }
        for part in [
            (!self.grouping.is_empty()).then(|| format!("by {}", grouping_name(&self.grouping))),
            self.hide_indirect.then(|| "direct only".to_string()),
        ]
        .into_iter()
        .flatten()
        {
            line.push_str(&format!("{}{}", if line.is_empty() { "" } else { "  " }, self.c.dim(&part)));
        }
        println!("{}", if line.is_empty() { self.c.dim("everything") } else { line });
    }

    /// Sets the text; prints the state, the result count and the suggestions.
    fn suggest(&mut self, text: &str) -> Result<()> {
        self.text = Some(text.to_string());
        self.status();
        self.refresh()?;
        println!("{}", self.c.dim(&format!("  {} (enter lists them)", self.results.summary(&self.grouping))));
        self.suggestions = self.client.suggest(&self.query())?;
        if self.suggestions.is_empty() {
            println!("{}", self.c.dim("  (no suggestions)"));
        }
        for (i, s) in self.suggestions.iter().enumerate() {
            let k = kind(&s.entity.pill());
            let k = if k == "artist" { self.c.cyan(k) } else { self.c.yellow(k) };
            let by = s.entity.by(&self.query().pills);
            let by = if by.is_empty() { by } else { self.c.dim(&format!(" ({by})")) };
            let rest = if s.remaining_text.is_empty() {
                String::new()
            } else {
                self.c.dim(&format!("  + \"{}\"", s.remaining_text))
            };
            println!("{} {}{by}  {k}{rest}", self.c.dim(&format!("{:>3}.", i + 1)), s.entity.name());
        }
        if !self.suggestions.is_empty() {
            let n = self.suggestions.len();
            let hint = format!("enter {} to add {} as a pill", range(n), if n == 1 { "it" } else { "one" });
            println!("  {}", self.c.dim(&hint));
        }
        Ok(())
    }

    fn pick(&mut self, n: usize) -> Result<()> {
        let s = self
            .suggestions
            .get(n.wrapping_sub(1))
            .ok_or_else(|| anyhow::anyhow!("no suggestion {n} (search a number with `s {n}`)"))?
            .clone();
        self.pills.push((s.entity.pill(), s.entity.name().to_string()));
        self.text = Some(s.remaining_text).filter(|t| !t.is_empty());
        self.suggestions.clear();
        self.show_results()
    }

    fn drop_pill(&mut self, n: Option<usize>) -> Result<()> {
        let i = match n {
            Some(n) if (1..=self.pills.len()).contains(&n) => n - 1,
            None if !self.pills.is_empty() => self.pills.len() - 1,
            _ => anyhow::bail!("no such pill"),
        };
        self.pills.remove(i);
        self.show_results()
    }

    fn show_results(&mut self) -> Result<()> {
        self.list_results(MAX_ROWS)
    }

    /// The state line, then the result list.
    fn list_results(&mut self, max: usize) -> Result<()> {
        self.status();
        // The result list is now the last list: bare numbers refer to it.
        self.suggestions.clear();
        self.refresh()?;
        let c = &self.c;
        let pills = self.query().pills;
        if self.lines.is_empty() && self.results.hidden == 0 {
            println!("{}", c.dim("  (no results)"));
        }
        let mut n = 0;
        for line in self.results.outline(&self.grouping, &pills, |_| true) {
            if n == max {
                break;
            }
            let indent = "  ".repeat(line.depth);
            let text = match &line.item {
                Item::Divider(key) => {
                    println!("     {indent}{}", c.dim(&format!("── {}", key.divider(&pills))));
                    continue;
                }
                Item::Group(h) => self.header(h, &line.known(&pills)),
                Item::Result(r) => {
                    let row = self.row(&line, &r.row, &line.known(&pills));
                    match &line.heading {
                        Some(h) => format!("{} — {row}", self.header(h, &line.known_outside(&pills))),
                        None => row,
                    }
                }
            };
            n += 1;
            let via = line.via().map_or(String::new(), |v| format!(" — {}", c.yellow(&v)));
            println!("{} {indent}{text}{via}", c.dim(&format!("{n:>3}.")));
        }
        if self.lines.len() > max {
            println!("{}", c.dim(&format!("  … {} more (`r all` lists all)", self.lines.len() - max)));
        }
        if self.results.hidden > 0 {
            println!("{}", c.dim(&format!("  {} indirect hidden (`direct` shows them)", self.results.hidden)));
        }
        let narrow = if self.pills.is_empty() { "type text to narrow down" } else { "type text to narrow down, `x` drops the last pill" };
        if self.lines.is_empty() {
            println!("  {}", c.dim(narrow));
        } else {
            println!("  {}", c.dim(&format!("enter {} to expand a result; {narrow}", range(self.lines.len()))));
        }
        Ok(())
    }

    fn header(&self, h: &Header, known: &Known) -> String {
        let c = &self.c;
        let steps = h.shown(known).into_iter().map(|s| {
            let mut parts = vec![c.bold(&s.name)];
            parts.extend(Some(s.by).filter(|by| !by.is_empty()));
            parts.extend(s.year.map(|y| c.dim(&y.to_string())));
            parts.join(" — ")
        });
        let mut parts = vec![steps.collect::<Vec<_>>().join(" › ")];
        parts.extend(Some(h.note()).filter(|n| !n.is_empty()).map(|n| c.green(&n)));
        if h.indirect() {
            parts.push(c.yellow("indirect"));
        }
        parts.join(" — ")
    }

    fn row(&self, line: &Line, row: &Row, known: &Known) -> String {
        let c = &self.c;
        let text = match row {
            Row::Performance(p) => {
                let shown = known.credits(p);
                let mut parts = vec![];
                if shown.title {
                    let work = c.bold(&p.work);
                    parts.push(if shown.composers.is_empty() { work } else { format!("{}: {work}", names(&shown.composers, ", ")) });
                }
                match (shown.performers.is_empty(), shown.side) {
                    (false, 0) => parts.push(names(&shown.performers, " / ")),
                    (false, n) => parts.push(format!("{} {}", names(&shown.performers, " / "), c.dim(&format!("+{n}")))),
                    (true, 0) => {}
                    (true, n) => parts.push(c.dim(&format!("+{n}"))),
                }
                parts.extend(shown.year.map(|y| c.dim(&y.to_string())));
                if let Some(l) = p.length_ms {
                    parts.push(c.dim(&duration(l)));
                }
                // Under its only album, the badge says nothing.
                if !(line.within_kind("album") && p.owned_on.len() == 1) {
                    parts.push(c.green(&format!("on {}", count(p.owned_on.len(), "album"))));
                }
                parts.join(" — ")
            }
            Row::Album(a) => {
                let mut parts = vec![c.bold(&a.title)];
                parts.extend(known.credit(a));
                parts.push(c.dim(&a.year.map_or("?".into(), |y| y.to_string())));
                if let Some(v) = &a.owned_via {
                    parts.push(c.green(&format!("via {v}")));
                }
                parts.join(" — ")
            }
        };
        format!("{} {text}", c.magenta(row_kind(row)))
    }

    fn line(&self, n: usize) -> Result<&Line> {
        self.lines.get(n.wrapping_sub(1)).ok_or_else(|| anyhow::anyhow!("no result {n} (search a number with `s {n}`)"))
    }

    fn expand(&self, n: usize) -> Result<()> {
        let line = self.line(n)?;
        let row = match &line.item {
            Item::Result(r) => &r.row,
            Item::Group(h) if h.album().is_some() => &Row::Album(h.album().unwrap().clone()),
            _ => anyhow::bail!("only performances and albums can be expanded"),
        };
        let known = line.known(&self.query().pills);
        let dur = |ms: Option<i64>| ms.map_or(String::new(), duration);
        match row {
            Row::Performance(p) => {
                let p = self.client.performance(&p.id)?;
                println!("{}", self.c.bold(&row_title(row)));
                let side = p.summary.side_performers();
                if !side.is_empty() {
                    println!("  {} {}", self.c.dim("with"), names(&side, ", "));
                }
                for r in p.listed_recordings() {
                    println!("    {}  {}", r.title, self.c.dim(&dur(r.length_ms)));
                }
                for c in &p.owned_on {
                    // The enclosing album need not be named again.
                    let on = if known.album(&c.album.id) { self.c.dim("track") } else { format!("{} {}", self.c.dim("on"), self.c.green(&c.album.title)) };
                    println!("  {on} {}", self.c.dim(&c.track_ranges()));
                }
            }
            Row::Album(a) => {
                let a = self.client.album(&a.id)?;
                println!("{}", self.c.bold(&row_title(row)));
                for t in &a.tracks {
                    let pos = format!("{}-{:<2} ", t.position.disc, t.position.position);
                    println!("    {}{}  {}", self.c.dim(&pos), t.title, self.c.dim(&dur(t.length_ms)));
                }
            }
        }
        Ok(())
    }
}

/// "1" or "1–n": the numbers a list of n items accepts.
fn range(n: usize) -> String {
    if n == 1 { "1".into() } else { format!("1–{n}") }
}

/// "a w" or "album work"; `None` if it is no list of distinct keys.
fn parse_grouping(s: &str) -> Option<Vec<GroupKey>> {
    const KEYS: [GroupKey; 4] = [GroupKey::Album, GroupKey::Work, GroupKey::Composer, GroupKey::Performer];
    let mut out = vec![];
    for word in s.split_whitespace() {
        let key = KEYS.into_iter().find(|k| k.as_str() == word || k.as_str()[..1] == *word)?;
        if out.contains(&key) {
            return None;
        }
        out.push(key);
    }
    Some(out)
}

fn kind(p: &Pill) -> &'static str {
    match p {
        Pill::Artist(_) => "artist",
        Pill::Work(_) => "work",
        Pill::Album(_) => "album",
    }
}

fn row_kind(r: &Row) -> &'static str {
    match r {
        Row::Performance(_) => "perf ",
        Row::Album(_) => "album",
    }
}

fn row_title(r: &Row) -> String {
    match r {
        Row::Performance(p) => format!("{} — {}", p.title(&[]), names(&p.performers(), " / ")),
        Row::Album(a) => format!("{} — {}", a.title, a.artist),
    }
}

fn duration(ms: i64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// ANSI styling, off when stdout is not a terminal or `NO_COLOR` is set.
struct Colors {
    on: bool,
}

impl Colors {
    fn detect() -> Self {
        Self { on: std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none() }
    }

    fn paint(&self, code: &str, s: &str) -> String {
        if self.on { format!("\x1b[{code}m{s}\x1b[0m") } else { s.to_string() }
    }

    fn bold(&self, s: &str) -> String {
        self.paint("1", s)
    }
    fn dim(&self, s: &str) -> String {
        self.paint("2", s)
    }
    fn red(&self, s: &str) -> String {
        self.paint("31", s)
    }
    fn green(&self, s: &str) -> String {
        self.paint("32", s)
    }
    fn yellow(&self, s: &str) -> String {
        self.paint("33", s)
    }
    fn magenta(&self, s: &str) -> String {
        self.paint("35", s)
    }
    fn cyan(&self, s: &str) -> String {
        self.paint("36", s)
    }
    fn pill(&self, s: &str) -> String {
        if self.on { format!("\x1b[7m {s} \x1b[0m") } else { format!("[{s}]") }
    }
}
