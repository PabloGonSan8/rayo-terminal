//! AI agents running in panes, and which AI is used most, from the local logs of
//! Claude Code, Codex and OpenCode.

use std::collections::{HashMap, HashSet};
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

/// Agent name if `s` (a command line or window title) looks like one.
pub fn detect(s: &str) -> Option<&'static str> {
    let s = s.to_lowercase();
    // Title set by Claude Code ("✳ Claude Code"). Any other text only counts by its
    // first word: `cd claude-notes` is not an agent.
    if s.contains("claude code") {
        return Some("Claude Code");
    }
    let first = s.split_whitespace().next()?;
    let first = first.rsplit(['\\', '/']).next()?.trim_end_matches(".exe").trim_end_matches(".cmd");
    Some(match first {
        "claude" => "Claude Code",
        "codex" => "Codex",
        "gemini" => "Gemini CLI",
        "aider" => "Aider",
        "opencode" => "OpenCode",
        "copilot" => "Copilot CLI",
        "cursor-agent" => "Cursor Agent",
        "amp" => "Amp",
        "goose" => "Goose",
        _ => return None,
    })
}

/// Periods of the ranking, in days. `Entry::counts` follows this order.
pub const DAYS: [i64; 3] = [1, 7, 30];

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Count {
    /// Model responses. The ranking sorts by this: tokens are mostly re-read cache,
    /// so they measure conversation length more than use.
    pub replies: u64,
    pub tokens: u64,
}

impl Count {
    fn add(&mut self, o: Count) {
        self.replies += o.replies;
        self.tokens += o.tokens;
    }
}

/// Use of one model from one tool.
#[derive(Clone)]
pub struct Entry {
    tool: &'static str,
    model: String,
    counts: [Count; DAYS.len()],
}

/// Ranking row. `sub` is the tool of a model, or the most used model of a tool.
#[derive(Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub sub: String,
    pub count: Count,
}

/// Most used first, over `DAYS[period]`; by model or by tool.
pub fn ranking(entries: &[Entry], period: usize, by_tool: bool) -> Vec<Row> {
    let mut used: Vec<_> = entries.iter().filter(|e| e.counts[period].replies > 0).collect();
    used.sort_by_key(|e| std::cmp::Reverse(e.counts[period].replies));
    let mut rows: Vec<Row> = vec![];
    for e in used {
        let count = e.counts[period];
        if by_tool {
            // `used` is sorted, so the first model seen of a tool is its top one.
            if let Some(r) = rows.iter_mut().find(|r| r.name == e.tool) {
                r.count.add(count);
                continue;
            }
            rows.push(Row { name: e.tool.into(), sub: pretty(&e.model), count });
        } else {
            rows.push(Row { name: pretty(&e.model), sub: e.tool.into(), count });
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.count.replies));
    rows
}

/// Model id → readable name: "claude-opus-5-5" → "Claude Opus 5.5".
fn pretty(id: &str) -> String {
    let id = id.rsplit('/').next().unwrap_or(id);
    let id = id.split(':').next().unwrap_or(id);
    let number = |w: &str| w.bytes().all(|b| b.is_ascii_digit());
    let mut out = String::new();
    let mut after_number = false;
    for w in id.split('-').filter(|w| !w.is_empty()) {
        // Release date ("20251001"): noise.
        if w.len() == 8 && number(w) {
            continue;
        }
        if !out.is_empty() {
            // Claude ids write "5.5" as "5-5".
            out.push(if after_number && w.len() < 3 && number(w) { '.' } else { ' ' });
        }
        after_number = w.len() < 3 && number(w);
        // Acronyms (gpt, glm) have no vowels.
        if w.contains(['a', 'e', 'i', 'o', 'u']) {
            let mut c = w.chars();
            out.extend(c.next().map(|c| c.to_ascii_uppercase()));
            out.push_str(c.as_str());
        } else {
            out.push_str(&w.to_ascii_uppercase());
        }
    }
    out
}

/// Accumulates responses by tool and model.
struct Tally {
    now: i64,
    map: HashMap<(&'static str, String), [Count; DAYS.len()]>,
}

impl Tally {
    /// One response at `at` (Unix seconds). Those without tokens are failed requests.
    fn add(&mut self, tool: &'static str, model: &str, at: i64, tokens: u64) {
        let age = self.now - at;
        if tokens == 0 || age > DAYS[DAYS.len() - 1] * 86400 {
            return;
        }
        let counts = self.map.entry((tool, model.to_string())).or_default();
        for (c, days) in counts.iter_mut().zip(DAYS) {
            if age <= days * 86400 {
                c.add(Count { replies: 1, tokens });
            }
        }
    }
}

/// Use of every AI over the last 30 days. Slow (reads logs): call off the UI thread.
/// ponytail: rescans everything on each call (seconds with GBs of logs); cache per file
/// by modification time if it ever bothers.
pub fn usage() -> Vec<Entry> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
    let mut t = Tally { now, map: HashMap::new() };
    let Some(home) = dirs::home_dir() else { return vec![] };
    let mut seen = HashSet::new();
    for f in recent_logs(&home.join(".claude").join("projects")) {
        claude_log(lines(&f), &mut seen, &mut t);
    }
    for f in recent_logs(&home.join(".codex").join("sessions")) {
        codex_log(lines(&f), &mut t);
    }
    #[cfg(windows)]
    opencode_db(&home.join(".local/share/opencode/opencode.db"), &mut t);
    t.map.into_iter().map(|((tool, model), counts)| Entry { tool, model, counts }).collect()
}

/// `.jsonl` files under `dir` (any depth: subagents have their own folder) written
/// within the longest period.
fn recent_logs(dir: &Path) -> Vec<PathBuf> {
    let since = SystemTime::now() - Duration::from_secs(DAYS[DAYS.len() - 1] as u64 * 86400);
    let (mut out, mut dirs) = (vec![], vec![dir.to_path_buf()]);
    while let Some(d) = dirs.pop() {
        for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
            // `file_type` doesn't follow links, so a link to a parent can't loop.
            if f.file_type().is_ok_and(|t| t.is_dir()) {
                dirs.push(f.path());
            } else if f.path().extension().is_some_and(|e| e == "jsonl")
                && f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= since)
            {
                out.push(f.path());
            }
        }
    }
    out
}

/// Line by line: long sessions make logs of hundreds of MB.
fn lines(f: &Path) -> impl Iterator<Item = String> + use<> {
    let file = std::fs::File::open(f).ok();
    file.into_iter().flat_map(|f| std::io::BufReader::new(f).lines().map_while(Result::ok))
}

fn claude_log(lines: impl Iterator<Item = String>, seen: &mut HashSet<String>, t: &mut Tally) {
    for line in lines.filter(|l| l.contains("\"usage\"")) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        let (m, us) = (&v["message"], &v["message"]["usage"]);
        let (Some(model), Some(at)) = (m["model"].as_str(), v["timestamp"].as_str().and_then(parse_iso)) else {
            continue;
        };
        // Streamed messages repeat across lines (and resumed sessions across files).
        if let Some(id) = m["id"].as_str()
            && !seen.insert(id.to_string())
        {
            continue;
        }
        let tokens = ["input_tokens", "output_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"]
            .iter()
            .filter_map(|k| us[k].as_u64())
            .sum();
        t.add("Claude Code", model, at, tokens);
    }
}

fn codex_log(lines: impl Iterator<Item = String>, t: &mut Tally) {
    // The model comes in its own line, before the responses it applies to.
    let (mut model, mut last_total) = (String::new(), 0);
    for line in lines.filter(|l| l.contains("\"turn_context\"") || l.contains("\"token_count\"")) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        let p = &v["payload"];
        if v["type"] == "turn_context" {
            model = p["model"].as_str().unwrap_or_default().to_string();
        } else if p["type"] == "token_count" {
            let total = p["info"]["total_token_usage"]["total_tokens"].as_u64().unwrap_or(0);
            // Same running total = the event was repeated, not a new response.
            if total == last_total || model.is_empty() {
                continue;
            }
            last_total = total;
            let tokens = p["info"]["last_token_usage"]["total_tokens"].as_u64().unwrap_or(0);
            if let Some(at) = v["timestamp"].as_str().and_then(parse_iso) {
                t.add("Codex", &model, at, tokens);
            }
        }
    }
}

/// `data` column of an OpenCode assistant message; `ms` is its creation time.
fn opencode_message(ms: i64, data: &[u8], t: &mut Tally) {
    let Ok(v) = serde_json::from_slice::<Value>(data) else { return };
    let Some(model) = v["model"]["id"].as_str().or(v["modelID"].as_str()) else { return };
    let (tk, n) = (&v["tokens"], |v: &Value| v.as_u64().unwrap_or(0));
    let tokens = n(&tk["input"])
        + n(&tk["output"])
        + n(&tk["reasoning"])
        + n(&tk["cache"]["read"])
        + n(&tk["cache"]["write"]);
    t.add("OpenCode", model, ms / 1000, tokens);
}

/// OpenCode keeps its messages in SQLite. Read with the copy of SQLite that ships with
/// Windows 10+ instead of bundling one.
#[cfg(windows)]
fn opencode_db(path: &Path, t: &mut Tally) {
    use std::ffi::{CString, c_char, c_int, c_void};
    #[link(name = "winsqlite3", kind = "raw-dylib")]
    unsafe extern "system" {
        fn sqlite3_open_v2(file: *const c_char, db: *mut *mut c_void, flags: c_int, vfs: *const c_char) -> c_int;
        fn sqlite3_busy_timeout(db: *mut c_void, ms: c_int) -> c_int;
        fn sqlite3_prepare_v2(
            db: *mut c_void,
            sql: *const c_char,
            len: c_int,
            stmt: *mut *mut c_void,
            tail: *mut *const c_char,
        ) -> c_int;
        fn sqlite3_step(stmt: *mut c_void) -> c_int;
        fn sqlite3_column_int64(stmt: *mut c_void, col: c_int) -> i64;
        fn sqlite3_column_blob(stmt: *mut c_void, col: c_int) -> *const u8;
        fn sqlite3_column_bytes(stmt: *mut c_void, col: c_int) -> c_int;
        fn sqlite3_finalize(stmt: *mut c_void) -> c_int;
        fn sqlite3_close(db: *mut c_void) -> c_int;
    }
    const OPEN_READONLY: c_int = 1;
    const ROW: c_int = 100;
    let Some(file) = path.to_str().and_then(|p| CString::new(p).ok()).filter(|_| path.exists()) else {
        return;
    };
    let since = (t.now - DAYS[DAYS.len() - 1] * 86400) * 1000;
    // Current OpenCode writes `session_message` (old messages were copied to it);
    // versions before it only have `message`.
    let queries = [
        format!("SELECT time_created, data FROM session_message WHERE type = 'assistant' AND time_created > {since}"),
        format!("SELECT time_created, data FROM message WHERE time_created > {since}"),
    ];
    let null = std::ptr::null_mut;
    // SAFETY: strings are NUL-terminated and outlive the calls; `db` and `stmt` are used only
    // after a successful open / prepare and freed once (both free calls accept null); a
    // column's bytes are read before the next step, while SQLite keeps them alive.
    unsafe {
        let mut db = null();
        if sqlite3_open_v2(file.as_ptr(), &mut db, OPEN_READONLY, std::ptr::null()) == 0 {
            sqlite3_busy_timeout(db, 2000);
            for sql in queries {
                let Ok(sql) = CString::new(sql) else { continue };
                let mut stmt = null();
                if sqlite3_prepare_v2(db, sql.as_ptr(), -1, &mut stmt, null().cast()) != 0 {
                    continue; // no such table: try the older one
                }
                while sqlite3_step(stmt) == ROW {
                    let data = sqlite3_column_blob(stmt, 1);
                    if !data.is_null() {
                        let len = sqlite3_column_bytes(stmt, 1) as usize;
                        opencode_message(sqlite3_column_int64(stmt, 0), std::slice::from_raw_parts(data, len), t);
                    }
                }
                sqlite3_finalize(stmt);
                break;
            }
        }
        sqlite3_close(db);
    }
}

/// "YYYY-MM-DDTHH:MM:SS…" (UTC) → Unix seconds.
fn parse_iso(s: &str) -> Option<i64> {
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let secs = n(11..13)? * 3600 + n(14..16)? * 60 + n(17..19)?;
    // Days-from-civil (Howard Hinnant).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146097 + doe - 719468) * 86400 + secs)
}

/// 1234567 → "1.2M".
pub fn short(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..1_000_000 => format!("{:.1}k", n as f64 / 1e3),
        _ => format!("{:.1}M", n as f64 / 1e6),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_and_short() {
        assert_eq!(detect("claude --resume"), Some("Claude Code"));
        assert_eq!(detect("✳ Claude Code"), Some("Claude Code"));
        assert_eq!(detect("C:\\bin\\codex.exe exec"), Some("Codex"));
        assert_eq!(detect("cargo build"), None);
        assert_eq!(detect("cd claude-notes"), None);
        assert_eq!(detect("code ~/.claude"), None);
        assert_eq!(short(1_500), "1.5k");
    }

    #[test]
    fn parse_iso_should_read_log_timestamps() {
        assert_eq!(parse_iso("2025-11-19T16:52:39.123Z"), Some(1_763_571_159));
        assert_eq!(parse_iso("2000-02-29T00:00:00"), Some(951_782_400));
        assert_eq!(parse_iso("nope"), None);
    }

    #[test]
    fn pretty_should_read_like_a_name() {
        for (id, name) in [
            ("claude-opus-5-5", "Claude Opus 5.5"),
            ("claude-haiku-4-5-20251001", "Claude Haiku 4.5"),
            ("gpt-6-luna", "GPT 6 Luna"),
            ("deepseek-v4.1-flash-free", "Deepseek V4.1 Flash Free"),
            ("deepseek-ai/DeepSeek-V4.1-Flash-1214", "DeepSeek V4.1 Flash 1214"),
            ("glm-5.3-flash:cloud", "GLM 5.3 Flash"),
        ] {
            assert_eq!(pretty(id), name);
        }
    }

    /// One log of each tool, in its real shape, through to the ranking.
    #[test]
    fn logs_should_add_up_to_a_ranking() {
        let now = parse_iso("2026-12-22T12:00:00Z").unwrap();
        let mut t = Tally { now, map: HashMap::new() };
        let log = |s: &str| s.lines().map(String::from).collect::<Vec<_>>().into_iter();

        // "a" is repeated (streaming), "old" is out of every period, "err" has no tokens.
        let claude = r#"
{"timestamp":"2026-12-22T11:00:00.000Z","message":{"id":"a","model":"claude-opus-5-5","usage":{"input_tokens":1,"output_tokens":2,"cache_read_input_tokens":3,"cache_creation_input_tokens":4}}}
{"timestamp":"2026-12-22T11:00:01.000Z","message":{"id":"a","model":"claude-opus-5-5","usage":{"input_tokens":1,"output_tokens":2,"cache_read_input_tokens":3,"cache_creation_input_tokens":4}}}
{"timestamp":"2026-12-19T11:00:00.000Z","message":{"id":"b","model":"claude-haiku-5-5","usage":{"input_tokens":5}}}
{"timestamp":"2026-10-01T11:00:00.000Z","message":{"id":"old","model":"claude-opus-5-5","usage":{"input_tokens":5}}}
{"timestamp":"2026-12-22T11:00:00.000Z","message":{"id":"err","model":"<synthetic>","usage":{"input_tokens":0}}}"#;
        claude_log(log(claude), &mut HashSet::new(), &mut t);

        let codex = r#"
{"timestamp":"2026-12-18T12:00:00.000Z","type":"turn_context","payload":{"model":"gpt-6-luna"}}
{"timestamp":"2026-12-18T12:00:01.000Z","type":"event_msg","payload":{"type":"token_count","info":null}}
{"timestamp":"2026-12-18T12:00:02.000Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":10},"last_token_usage":{"total_tokens":10}}}}
{"timestamp":"2026-12-18T12:00:03.000Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":10},"last_token_usage":{"total_tokens":10}}}}
{"timestamp":"2026-12-18T12:00:04.000Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":25},"last_token_usage":{"total_tokens":15}}}}
{"timestamp":"2026-12-18T12:00:05.000Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":30},"last_token_usage":{"total_tokens":5}}}}"#;
        codex_log(log(codex), &mut t);

        let ms = (now - 60) * 1000;
        let new = br#"{"model":{"id":"deepseek-v4.1"},"tokens":{"input":1,"output":1,"reasoning":1,"cache":{"read":1,"write":0}}}"#;
        let old = br#"{"role":"assistant","modelID":"kimi-k3","tokens":{"input":7}}"#;
        let failed = br#"{"model":{"id":"glm-5.4"},"retry":{}}"#;
        for d in [&new[..], old, failed] {
            opencode_message(ms, d, &mut t);
        }

        let e: Vec<Entry> =
            t.map.into_iter().map(|((tool, model), counts)| Entry { tool, model, counts }).collect();
        let row = |name: &str, sub: &str, replies, tokens| Row {
            name: name.into(),
            sub: sub.into(),
            count: Count { replies, tokens },
        };
        // 7 days, by model.
        let week = ranking(&e, 1, false);
        assert_eq!(week[0], row("GPT 6 Luna", "Codex", 3, 30));
        assert_eq!(week.len(), 5);
        assert!(week.contains(&row("Claude Opus 5.5", "Claude Code", 1, 10)));
        // Last day: Codex wasn't used.
        let day = ranking(&e, 0, true);
        assert_eq!(day.len(), 2);
        assert_eq!((day[0].name.as_str(), day[0].count), ("OpenCode", Count { replies: 2, tokens: 11 }));
        assert_eq!(day[1], row("Claude Code", "Claude Opus 5.5", 1, 10));
    }

    /// `cargo test --release real_usage -- --ignored --nocapture`: this machine's ranking.
    #[test]
    #[ignore = "reads the logs of this computer"]
    fn real_usage() {
        let start = std::time::Instant::now();
        let e = usage();
        println!("{:?}", start.elapsed());
        for (period, days) in DAYS.iter().enumerate() {
            println!("{days} d: {:#?}\n{:#?}", ranking(&e, period, false), ranking(&e, period, true));
        }
    }
}
