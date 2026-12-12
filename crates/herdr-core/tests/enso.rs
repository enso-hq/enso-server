#![cfg(unix)]
//! What Enso Server changes in the CLI (`src/enso.rs`): no ring of terminals
//! showing each other, and, without the `viewer` feature, a CLI that is a
//! remote control for the Enso app, not a viewer.

mod common;

use common::*;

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
