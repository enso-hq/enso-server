#![cfg(unix)]
//! What Enso Server changes in the CLI (`src/enso.rs`): no ring of terminals
//! showing each other, and, without the `viewer` feature, a CLI that is a
//! remote control for the Enso app, not a viewer.

mod common;

use common::framed::Viewer;
use common::*;
use enso_server::wire;
use std::time::{Duration, Instant};

fn finished(s: &Session, t: &str) -> serde_json::Value {
    wait_until("it to finish", || get(s, t)["state"] == "finished");
    get(s, t)
}

#[test]
fn two_terminals_cannot_show_each_other() {
    let s = Session::new();
    let bin = s.bin.display().to_string();
    let a = run(&s, &["sh"]);
    let b = run(&s, &["env", "ENSO_NEST=1", &bin, "attach", &a]);
    wait_until("b to show a", || text(&s, &b).contains('$') || !text(&s, &b).trim().is_empty());
    // Typed in a, which b shows: a asks to show b.
    s.json(&["send", &a, &format!("ENSO_NEST=1 {bin} attach {b}; echo code-$?")]);
    wait_until("the refusal", || text(&s, &a).contains("code-1"));
    let said = text(&s, &a);
    assert!(said.contains(&format!("{b} already shows {a}")), "{said}");
    assert_eq!(get(&s, &b)["state"], "live", "the first viewer is untouched");
    // Once b's viewer is gone, a may show another terminal again.
    s.json(&["kill", &b]);
    finished(&s, &b);
    let c = run(&s, &["sh", "-c", "echo i-am-c; sleep 100"]);
    s.json(&["send", &a, &format!("ENSO_NEST=1 {bin} attach {c}")]);
    wait_until("a to show c", || text(&s, &a).contains("i-am-c"));
}

/// A viewer of an `enso attach` (with `env`) to a program that prints its input
/// as `cat -v` does, and that program's terminal.
fn attached(s: &Session, env: &[&str]) -> (Viewer, String) {
    let inner = run(s, &["sh", "-c", "stty raw -echo; echo inner-ready; exec cat -uv"]);
    let bin = s.bin.display().to_string();
    let attach = [&["env", "ENSO_NEST=1"], env, &[&bin, "attach", &inner]].concat();
    let mut v = Viewer::attach(s, &run(s, &attach), 80, 24, serde_json::json!({}));
    v.shows("inner-ready");
    (v, inner)
}

fn resize(v: &mut Viewer, cols: u16) {
    v.conn.send(v.channel, wire::RESIZE, &[cols.to_le_bytes(), 24u16.to_le_bytes()].concat());
}

#[test]
fn a_resize_reaches_the_program_at_once_and_a_burst_ends_on_its_last_size() {
    let s = Session::new();
    let (mut v, inner) = attached(&s, &[]);
    let mut events = s.connect();
    events.call(1, "events.subscribe", serde_json::json!({}));
    let mut follows = |v: &mut Viewer, cols: u16| {
        let start = Instant::now();
        resize(v, cols);
        next_event(&mut events, |e| {
            let e = &e["params"];
            e["type"] == "size" && e["terminal"] == inner && e["data"]["cols"] == cols
        });
        start.elapsed()
    };
    let mut took: Vec<_> = (0..21).map(|i| follows(&mut v, 90 + i)).collect();
    took.sort();
    assert!(took[10] < Duration::from_millis(30), "{took:?}");
    for cols in 120..150 {
        resize(&mut v, cols);
    }
    let last = follows(&mut v, 150);
    assert!(last < Duration::from_millis(500), "{last:?}");
}

#[test]
fn a_resize_does_not_cut_short_the_wait_for_the_rest_of_a_sequence() {
    let s = Session::new();
    let (mut v, _) = attached(&s, &[]);
    v.typed(b"\x1b]11;rgb:ff");
    std::thread::sleep(Duration::from_millis(5));
    resize(&mut v, 90);
    std::thread::sleep(Duration::from_millis(10));
    v.typed(b"/00/00\x1b\\typed");
    v.shows("typed");
    assert!(!v.text().contains("rgb"), "a color reply was typed into the program:\n{}", v.text());
}

#[test]
fn a_lone_esc_is_typed_almost_at_once() {
    let s = Session::new();
    let (mut v, _) = attached(&s, &[]);
    let mut took: Vec<_> = (0..11)
        .map(|_| {
            let (start, had) = (Instant::now(), v.received);
            v.typed(b"\x1b");
            v.until("the esc", |v| v.received > had);
            start.elapsed()
        })
        .collect();
    took.sort();
    assert!(took[5] < Duration::from_millis(35), "{took:?}");
}

#[test]
fn a_sequence_cut_after_its_esc_is_not_typed() {
    if slow_runner() {
        return eprintln!("skipped: the time to finish a sequence needs a runner that keeps time");
    }
    let s = Session::new();
    // Over ssh the rest may come a packet later; here it is right behind. A busy
    // machine can add more than either wait, so one clean try of three is enough.
    for (env, gap) in [(&[][..], 3), (&["SSH_CONNECTION=10.0.0.1 1 10.0.0.2 22"], 20)] {
        let clean = (0..3).any(|_| {
            let (mut v, _) = attached(&s, env);
            for rest in [&b"[O"[..], b"]11;rgb:ff/00/00\x1b\\", b"[6;20;10t"] {
                v.typed(b"\x1b");
                std::thread::sleep(Duration::from_millis(gap));
                v.typed(rest);
            }
            v.typed(b"typed");
            v.shows("typed");
            v.text().split_whitespace().eq(["inner-ready", "typed"])
        });
        assert!(clean, "{env:?}");
    }
}

#[test]
fn an_attach_ends_with_its_program() {
    let s = Session::new();
    let (mut v, inner) = attached(&s, &[]);
    s.json(&["kill", &inner]);
    let start = Instant::now();
    v.until("client exit", |v| v.closed.is_some());
    assert!(start.elapsed() < Duration::from_millis(500), "{:?}", start.elapsed());
}

#[cfg(not(feature = "viewer"))]
mod remote_control {
    use super::*;

    #[test]
    fn bare_enso_in_a_terminal_prints_the_help_and_starts_nothing() {
        let s = Session::new();
        let bin = s.bin.display().to_string();
        run(&s, &["--name", "alpha", "sleep", "100"]);
        let bare = run(&s, &[&bin]);
        assert_eq!(finished(&s, &bare)["exit_code"], 0);
        let said = text(&s, &bare);
        for part in ["Common commands:", "Paste text into a terminal", "show", "Agent? Run: enso --skill"] {
            assert!(said.contains(part), "missing {part:?} in {said}");
        }
        assert!(!said.contains("attach") && !said.contains("alpha"), "{said}");
        assert_eq!(s.json(&["ls"])["terminals"].as_array().unwrap().len(), 1, "and starts nothing");
    }

    #[test]
    fn attach_is_out_of_the_help_and_refuses_to_nest() {
        let s = Session::new();
        let bin = s.bin.display().to_string();
        let help = String::from_utf8(s.enso(&["--help"]).stdout).unwrap();
        assert!(!help.contains("attach"), "{help}");
        assert!(String::from_utf8(s.enso(&["attach", "--help"]).stdout).unwrap().contains("--observe"), "still there");

        let a = run(&s, &["sh", "-c", "echo i-am-a; sleep 100"]);
        let nested = run(&s, &[&bin, "attach", &a]);
        assert_eq!(finished(&s, &nested)["exit_code"], 1);
        let said = text(&s, &nested);
        assert!(said.contains("inside another") && said.contains("enso show"), "{said}");
        // Whoever means it can.
        let meant = run(&s, &["env", "ENSO_NEST=1", &bin, "attach", &a]);
        wait_until("the nested viewer", || text(&s, &meant).contains("i-am-a"));
    }

    #[test]
    fn show_asks_the_app_for_the_tab_and_reports_what_the_app_did() {
        let s = Session::new();
        let tab = run(&s, &["--name", "enso-1a2b", "sleep", "100"]);
        // Nobody follows: the request is taken back.
        let (code, err) = s.err(&["show", "enso-1a2b"]);
        assert_eq!((code, err["error"]["kind"].as_str()), (5, Some("unavailable")), "{err}");
        assert!(get(&s, &tab)["labels"]["enso.show"].is_null(), "no request left behind");
        // The app sees the label and removes it once the tab is in front.
        std::thread::scope(|scope| {
            scope.spawn(|| {
                wait_until("the request", || !get(&s, &tab)["labels"]["enso.show"].is_null());
                s.json(&["label", &tab, "enso.show="]);
            });
            assert_eq!(s.json(&["show", "enso-1a2b"])["shown"], tab.as_str());
        });
        // A terminal Enso did not start has no tab.
        let other = run(&s, &["sleep", "100"]);
        let (code, err) = s.err(&["show", &other]);
        assert_eq!(code, 1);
        assert!(err["error"]["message"].as_str().unwrap().contains("not one of Enso's tabs"), "{err}");
    }
}
