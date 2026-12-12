//! Enso Server: what this fork of herdrdev/herdr-core builds without, in one place.
//!
//! Upstream's files stay; a Cargo feature (all off by default) decides whether
//! each part can start. Search for `crate::enso::` to find every gate.

use crate::rpc::RpcError;

/// Herdr's encrypted device network (iroh, relays, Herdr Cloud login). Off: the
/// core never opens an endpoint and the login, join, invite and network commands refuse.
pub(crate) const NETWORK: bool = cfg!(feature = "network");

/// Linux: start the core and holders as systemd user services. Off: they start
/// as plain detached processes, as they do where no user manager runs.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) const SYSTEMD: bool = cfg!(feature = "systemd");

/// Download builds from upstream's release service (`update`, and installing on a
/// machine of another kind). Off: only `update --from <file>` and copying this build.
pub(crate) const RELEASES: bool = cfg!(feature = "releases");

#[cfg(all(windows, not(feature = "windows")))]
compile_error!("Enso Server does not build for Windows; `--features windows` builds upstream's port, unsupported");

pub(crate) fn off(what: &str) -> RpcError {
    RpcError::new("unavailable", format!("{what} is not part of Enso Server"), "")
}

/// The CLI as a viewer, as upstream ships it: bare `enso` opens a picker and
/// attaches, and `attach` is in the help and works inside another terminal.
/// Off: Enso shows every terminal as a tab, so the CLI is a remote control.
/// Bare `enso` prints the help, `attach` is hidden and refuses to nest,
/// and `enso show` asks the app for the tab.
pub(crate) const VIEWER: bool = cfg!(feature = "viewer");

const HELP: &str = include_str!("enso-help.txt");

/// `enso --help`: ours while the CLI is a remote control.
pub(crate) fn help(upstream: &'static str) -> String {
    use std::io::IsTerminal;
    if VIEWER {
        return upstream.to_string();
    }
    let color = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    if color { colored(HELP) } else { HELP.to_string() }
}

/// The help as a terminal shows it: headings bold, command names in cyan.
fn colored(help: &str) -> String {
    let line = |line: &str| match line.strip_prefix("  ") {
        _ if line.ends_with(':') => format!("\x1b[1m{line}\x1b[22m"),
        // A command row: its name, then two or more spaces, then what it does.
        Some(row) if row.starts_with(|c: char| c.is_ascii_lowercase()) && row.contains("  ") => {
            let (name, rest) = row.split_once("  ").unwrap_or((row, ""));
            format!("  \x1b[36m{name}\x1b[39m  {rest}")
        }
        _ => line.to_string(),
    };
    help.lines().map(line).collect::<Vec<_>>().join("\n") + "\n"
}

/// What bare `enso` prints in a terminal: the help, and nothing about what runs.
pub(crate) fn overview() -> String {
    help("").trim_end().to_string()
}

/// What the remote control prints for people: plain words in plain columns,
/// as `rex` does, with nothing a person has to decode.
mod words {
    use serde_json::Value;

    /// The tab's title as Enso shows it (the app keeps this label current),
    /// else a name someone gave it. Enso's own names (`enso-…`) say nothing.
    pub(super) fn title(t: &Value) -> Option<&str> {
        let given = t["name"].as_str().filter(|n| !n.is_empty() && !n.starts_with("enso-"));
        t["labels"][super::TITLE].as_str().filter(|l| !l.is_empty()).or(given)
    }

    /// The program in front: an agent by its name, else the process.
    pub(super) fn running(t: &Value) -> String {
        if t["state"] != "live" {
            return "finished".into();
        }
        let last = |path: &str| path.rsplit('/').next().unwrap_or_default().trim_start_matches('-').to_string();
        let front = &t["foreground"];
        let names = [&t["status"]["app"], &front["name"], &front["argv"][0], &t["argv"][0]];
        names.iter().filter_map(|v| v.as_str()).map(last).find(|n| !n.is_empty()).unwrap_or_else(|| "-".into())
    }

    pub(super) fn cwd(t: &Value) -> &str {
        t["foreground"]["cwd"].as_str().or_else(|| t["cwd"].as_str()).unwrap_or_default()
    }

    /// The last folder of the path, `~` for home.
    pub(super) fn folder(t: &Value) -> String {
        let cwd = cwd(t).trim_end_matches('/');
        if std::env::var("HOME").is_ok_and(|home| home.trim_end_matches('/') == cwd) {
            return "~".into();
        }
        cwd.rsplit('/').next().filter(|f| !f.is_empty()).unwrap_or("-").into()
    }

    /// "14d 17h", "2h 5m", "40s".
    pub(super) fn span(ms: u64) -> String {
        let s = ms / 1000;
        match s {
            0..60 => format!("{s}s"),
            60..3600 => format!("{}m", s / 60),
            3600..86400 => format!("{}h {}m", s / 3600, s % 3600 / 60),
            _ => format!("{}d {}h", s / 86400, s % 86400 / 3600),
        }
    }
}

/// The label Enso keeps on a tab's terminal: the tab's title.
const TITLE: &str = "enso.title";

/// `enso ls`: one row per terminal, what a person calls it first.
pub(crate) fn table(r: &serde_json::Value) -> Option<String> {
    if VIEWER {
        return None;
    }
    let mut rows = vec![["ID", "TITLE", "RUNNING", "FOLDER"].map(String::from)];
    for t in r["terminals"].as_array().into_iter().flatten() {
        rows.push([
            t["address"].as_str().unwrap_or("?").into(),
            words::title(t).unwrap_or("-").into(),
            words::running(t),
            words::folder(t),
        ]);
    }
    let width = |c: usize| rows.iter().map(|row| row[c].chars().count()).max().unwrap_or(0);
    let widths = [width(0), width(1), width(2)];
    let mut out: Vec<String> = match rows.len() {
        1 => vec!["no terminals".into()],
        _ => rows
            .iter()
            .map(|row| {
                let cells: Vec<String> =
                    (0..3).map(|c| format!("{}{}", row[c], " ".repeat(widths[c] - row[c].chars().count()))).collect();
                format!("{}  {}", cells.join("  "), row[3])
            })
            .collect(),
    };
    if let Some(n) = r["hidden_finished"].as_u64().filter(|n| *n > 0) {
        out.push(format!("{n} finished not shown (enso ls --all)"));
    }
    Some(out.join("\n"))
}

/// `enso get`: one fact a line, and only the facts it has.
pub(crate) fn record(t: &serde_json::Value) -> Option<String> {
    if VIEWER {
        return None;
    }
    let state = match (t["state"].as_str(), t["exit_code"].as_i64(), t["signal"].as_i64()) {
        (Some("live"), ..) => "running".to_string(),
        (_, Some(code), _) => format!("finished (exit {code})"),
        (_, _, Some(signal)) => format!("finished (signal {signal})"),
        _ => "finished".into(),
    };
    let argv: Vec<&str> = t["argv"].as_array().into_iter().flatten().filter_map(|v| v.as_str()).collect();
    let labels: Vec<String> = t["labels"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, _)| k.as_str() != TITLE)
        .map(|(k, v)| format!("{k}={}", v.as_str().unwrap_or_default()))
        .collect();
    let facts = [
        ("id", t["address"].as_str().unwrap_or("?").to_string()),
        ("title", words::title(t).unwrap_or_default().into()),
        ("state", state),
        ("running", if t["state"] == "live" { words::running(t) } else { String::new() }),
        ("folder", words::cwd(t).into()),
        ("command", argv.join(" ")),
        ("pid", t["pid"].as_u64().map(|p| p.to_string()).unwrap_or_default()),
        ("name", t["name"].as_str().unwrap_or_default().into()),
        ("parent", t["parent"].as_str().unwrap_or_default().into()),
        ("labels", labels.join(" ")),
    ];
    let lines = facts.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k}: {v}"));
    Some(lines.collect::<Vec<_>>().join("\n"))
}

/// A change to one terminal, in one line: "t2 killed".
pub(crate) fn did(t: &serde_json::Value, what: &str) -> Option<String> {
    (!VIEWER).then(|| format!("{} {what}", t["address"].as_str().unwrap_or("?")))
}

/// `enso send` that worked says nothing; one the program ignored says so.
pub(crate) fn sent(r: &serde_json::Value, upstream: String) -> String {
    match (VIEWER || !r["wait"].is_null(), r["started"].as_bool()) {
        (true, _) => upstream,
        (_, Some(false)) => "sent, but it did not start working".into(),
        _ => String::new(),
    }
}

/// What a command that worked prints: nothing, where upstream confirms.
pub(crate) fn done(upstream: &str) -> String {
    if VIEWER { upstream.into() } else { String::new() }
}

/// Nothing to print: a command that worked and has nothing to say.
pub(crate) fn quiet(human: &str) -> bool {
    !VIEWER && human.is_empty()
}

/// `enso server status`: the facts a person asks for, the version first.
pub(crate) fn status(r: &serde_json::Value) -> Option<String> {
    if VIEWER {
        return None;
    }
    Some(format!(
        "version: {}\nstate: running\nup: {}\npid: {}\nterminals: {}",
        r["version"].as_str().unwrap_or("?").trim_start_matches("enso "),
        words::span(r["uptime_ms"].as_u64().unwrap_or(0)),
        r["pid"],
        r["live"],
    ))
}

/// A command line enso cannot read, said the way `rex` says it; then exit.
pub(crate) fn usage(e: &clap::Error, message: &str) {
    if VIEWER || !e.use_stderr() {
        return;
    }
    eprintln!("error: {message}\n\nUsage:\n  enso [command] [flags]\n\nRun \"enso --help\" for more information.");
    std::process::exit(2);
}

/// The commands a piped bare `enso` names.
pub(crate) fn commands() -> serde_json::Value {
    let see = if VIEWER { "enso attach <t>" } else { "enso show <t>" };
    serde_json::json!(["enso run <cmd>", "enso ls", "enso read <t>", see, "enso --skill"])
}

/// `enso attach` typed inside an enso terminal puts one terminal in another,
/// and two that show each other repeat their output forever. A pipe is not a
/// terminal to nest in, and `ENSO_NEST=1` is for whoever means it.
pub(crate) fn nesting() -> Result<(), RpcError> {
    use std::io::IsTerminal;
    let Some(inside) = crate::client::terminal_id().filter(|_| !VIEWER) else { return Ok(()) };
    if !std::io::stdin().is_terminal() || std::env::var_os("ENSO_NEST").is_some_and(|v| v == "1") {
        return Ok(());
    }
    Err(RpcError::new(
        "refused",
        format!("you are in {inside}: attaching here would put one terminal inside another"),
        "Enso already shows it as a tab: `enso show <t>` brings it forward (ENSO_NEST=1 attaches anyway)",
    ))
}

/// Whether `from`, attached to `target`, would end up showing itself: `shows`
/// lists who already shows whom, as (the terminal a viewer runs in, the one it shows).
fn rings(shows: &[(u32, u32)], target: u32, from: u32) -> bool {
    let mut reached = vec![target];
    let mut next = 0;
    while let Some(&at) = reached.get(next) {
        if at == from {
            return true;
        }
        for (_, shown) in shows.iter().filter(|(viewer, _)| *viewer == at) {
            if !reached.contains(shown) {
                reached.push(*shown);
            }
        }
        next += 1;
    }
    false
}

/// Refuses an attach that would close a ring of terminals showing each other.
pub(crate) fn no_ring(st: &crate::runtime::State, target: u32, from: Option<u32>) -> Result<(), RpcError> {
    let Some(from) = from else { return Ok(()) };
    let shows: Vec<(u32, u32)> = st
        .viewers
        .iter()
        .flat_map(|(shown, viewers)| viewers.iter().filter_map(|v| v.from.map(|viewer| (viewer, *shown))))
        .collect();
    if !rings(&shows, target, from) {
        return Ok(());
    }
    let (target, from) = (crate::terminals::address(target), crate::terminals::address(from));
    Err(RpcError::new(
        "refused",
        format!(
            "{target} already shows {from}, the terminal you are in: showing each other, they would repeat their output forever"
        ),
        format!("detach the viewer in {target} first"),
    ))
}

/// Remembers the terminal a new viewer runs in, for `no_ring`.
pub(crate) fn came_from(
    st: &mut crate::runtime::State,
    conn: &std::sync::Arc<crate::wire::Conn>,
    channel: u32,
    from: Option<u32>,
) {
    let viewers = st.viewers.values_mut().flatten();
    if let Some(v) = viewers.filter(|v| std::sync::Arc::ptr_eq(&v.conn, conn)).find(|v| v.channel == channel) {
        v.from = from;
    }
}

/// The label `enso show` sets and the Enso app removes once the tab is in front.
const SHOW: &str = "enso.show";

#[derive(clap::Args)]
pub struct ShowArgs {
    /// The terminal: `t7` or a name.
    terminal: String,
}

/// `enso show <t>`: asks the Enso app to bring that terminal's tab forward, and
/// waits for the app to say it did. Returns the JSON result and the line for a person.
pub(crate) fn show(
    call: impl Fn(&str, serde_json::Value) -> Result<serde_json::Value, RpcError>,
    args: ShowArgs,
) -> Result<(serde_json::Value, String), RpcError> {
    use serde_json::json;
    let t = call("terminal.get", json!({"terminal": args.terminal}))?;
    let address = t["address"].as_str().unwrap_or_default().to_string();
    // Enso names the terminals of its tabs `enso-<tab>`; any other has no tab to show.
    if t["state"] != "live" || !t["name"].as_str().is_some_and(|n| n.starts_with("enso-")) {
        let why = if t["state"] == "live" { "is not one of Enso's tabs" } else { "has finished" };
        return Err(RpcError::new("refused", format!("{address} {why}"), format!("see it with: enso read {address}")));
    }
    let label = |value: String| call("terminal.label", json!({"terminal": address, "labels": {SHOW: value}}));
    label(crate::runtime::now_ms().to_string())?;
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        if call("terminal.get", json!({"terminal": address}))?["labels"][SHOW].is_null() {
            return Ok((json!({"shown": address}), format!("{address} is in front in Enso")));
        }
    }
    label(String::new())?;
    Err(RpcError::new("unavailable", "Enso did not answer", "is the Enso app running?"))
}

#[cfg(test)]
mod tests {
    use super::rings;

    #[test]
    fn colored_help_differs_from_plain_help_only_in_color() {
        let colored = super::colored(super::HELP);
        assert!(
            colored.contains("\x1b[1mCommon commands:\x1b[22m") && colored.contains("  \x1b[36msend\x1b[39m  Paste")
        );
        assert!(colored.contains("\n  enso [command] [flags]\n"), "the usage line is not a command");
        assert_eq!(
            colored.replace("\x1b[1m", "").replace("\x1b[22m", "").replace("\x1b[36m", "").replace("\x1b[39m", ""),
            super::HELP
        );
    }

    #[test]
    fn ls_and_get_use_a_persons_words() {
        if super::VIEWER {
            return;
        }
        let tab = serde_json::json!({"address": "t1", "name": "enso-562c533e91a2", "state": "live", "pid": 7,
            "argv": ["env", "zsh"], "cwd": "/x/blender-fun", "labels": {"enso.title": "Blender fun"},
            "foreground": {"name": "zsh", "argv": ["-zsh"], "cwd": "/x/rex-chat-app"}});
        let bare = serde_json::json!({"address": "t7", "state": "live", "argv": ["/bin/zsh"], "cwd": "/x/y",
            "status": {"app": "claude-code", "state": "idle"}});
        let r = serde_json::json!({"terminals": [tab, bare], "hidden_finished": 3});
        let want = "ID  TITLE        RUNNING      FOLDER\n\
                    t1  Blender fun  zsh          rex-chat-app\n\
                    t7  -            claude-code  y\n\
                    3 finished not shown (enso ls --all)";
        assert_eq!(super::table(&r).unwrap(), want);
        assert_eq!(super::table(&serde_json::json!({"terminals": []})).unwrap(), "no terminals");
        let want = "id: t1\ntitle: Blender fun\nstate: running\nrunning: zsh\nfolder: /x/rex-chat-app\n\
                    command: env zsh\npid: 7\nname: enso-562c533e91a2";
        assert_eq!(super::record(&r["terminals"][0]).unwrap(), want);
        assert_eq!(super::did(&r["terminals"][0], "killed").unwrap(), "t1 killed");
        let status = serde_json::json!({"version": "enso 0.1.26", "uptime_ms": 1_270_800_000u64, "pid": 9, "live": 6});
        assert_eq!(
            super::status(&status).unwrap(),
            "version: 0.1.26\nstate: running\nup: 14d 17h\npid: 9\nterminals: 6"
        );
    }

    #[test]
    fn a_ring_of_terminals_showing_each_other_is_seen_before_it_closes() {
        assert!(rings(&[], 3, 3), "itself");
        assert!(!rings(&[], 2, 1), "the first viewer");
        assert!(rings(&[(2, 1)], 2, 1), "t2 shows t1, and t1 asks for t2");
        assert!(rings(&[(2, 3), (3, 1)], 2, 1), "through a third");
        assert!(!rings(&[(2, 3), (4, 1)], 2, 1), "others showing others");
        assert!(!rings(&[(1, 2)], 2, 1), "a second viewer of the same terminal");
        assert!(rings(&[(2, 3), (3, 2), (3, 1)], 2, 1), "past a ring that is already there");
    }
}
