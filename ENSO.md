# Enso Server

A light fork of [herdr-core](https://github.com/herdrdev/herdr-core): the background process that will sit
behind every Enso tab. It runs programs in terminals, keeps them alive, and relays their bytes to viewers.

The fork changes three things and nothing else: the **names**, so it can never meet a real herdr-core install,
a few **parts switched off**, and a **CLI that is a remote control** for the Enso app instead of a viewer. All
three are built so that merging upstream stays cheap.

## Names

| | herdr-core | Enso Server |
|---|---|---|
| Product | Herdr Core | Enso Server |
| Binary, Cargo package | `herdr-core` | `enso-server` |
| Command | `hc` | `enso` (a link to `enso-server`) |
| Environment | `HC_*`, `_HC_*` | `ENSO_*`, `_ENSO_*` |
| State | `~/.local/state/herdr-core/<session>/` | `~/.local/state/enso-server/<session>/` |
| Socket | `…/herdr-core/<session>/<session>.sock` | `…/enso-server/<session>/<session>.sock` |
| Config, templates | `~/.config/herdr-core/` | `~/.config/enso-server/` |
| Install folder | `~/.local/share/herdr-core` | `~/.local/share/enso-server` |
| macOS bundle | `Herdr Core.app`, `dev.herdr.core` | `Enso Server.app`, `com.amanchaudhary.enso.server` |
| launchd jobs | `dev.herdr.core.<pid>.<time>` | `com.amanchaudhary.enso.server.<pid>.<time>` |
| On other machines | `herdr-core connect` | `enso-server connect` |

The environment is renamed too, on purpose: a terminal started by hc carries `HC_SOCKET` and `HC_TERMINAL_ID`,
and an `enso` run inside it must not follow them to hc's core (and the other way round).

Every rename is one line in [`scripts/enso-rebrand`](scripts/enso-rebrand), and the names are changed nowhere
by hand. No file or folder is renamed: `crates/herdr-core`, `skills/herdr-core` and `schema/hc.openrpc.json`
keep their paths. Left as upstream wrote them: `LICENSE`, `CHANGELOG.md`, the third-party notices,
and the names of Herdr's own services (`herdr.dev` hosts, `HERDR_RELEASES_URL`, `herdr-invite`), which are
switched off here.

## Switched off

Upstream's files all stay. Five Cargo features, off by default, decide what can start; the switches are in
[`crates/herdr-core/src/enso.rs`](crates/herdr-core/src/enso.rs), and `grep -rn 'crate::enso::' crates` finds
each place one is read (seventeen lines in six upstream files).

| Feature | Off means |
|---|---|
| `network` | Herdr's encrypted device network (iroh, relays, Herdr Cloud). The core never opens an endpoint; `enso login`, `join`, `invite`, `network` and the `network.login.start` call refuse; `network` is not in the features a core reports. Its integration tests need the feature. |
| `systemd` | On Linux the core and holders start as plain detached processes, not systemd user services, and nothing turns on lingering. |
| `releases` | Nothing is downloaded from upstream's release service: `enso update` needs `--from <file>`, and `enso machine add` can only copy this build to a machine of the same kind. |
| `windows` | Building for Windows stops with an error. |
| `viewer` | The CLI is a remote control, not a viewer: see below. |

## A remote control, not a viewer

Enso shows every terminal as a tab, and each tab is itself an `enso attach`. A person who runs `attach` by hand
in a tab puts one terminal inside another, and two terminals that show each other repeat their output forever
(a flood of focus reports and colour replies typed into the shell). So, with `viewer` off:

- Bare `enso` in a terminal prints the help and exits, as bare `rex` does. It opens no picker and starts no
  shell. Piped, it prints what upstream prints.
- `enso --help` is our own text, [`src/enso-help.txt`](crates/herdr-core/src/enso-help.txt), laid out as Rex lays out its own, and
  listing only what Enso offers: no `attach`, and none of `machine`, `exec`, `file`, `put`, `templates`, `keep`,
  `label`, `update`, `connect` or `schema`. Those still work when typed. One line of `tests/m0.rs` allows this.
- What people read is in a person's words (`mod words` in `enso.rs`): `enso ls` is `ID TITLE RUNNING FOLDER`, where
  the title is the tab's (the app keeps it in the `enso.title` label); `enso get` is one fact a line; `kill` and
  `label` answer in one line; `send` and `keys` that worked print nothing; `server status` leads with the version.
  JSON output is upstream's, unchanged. Upstream's `help.txt` is untouched.
- `enso attach` still works (Enso's tabs use it, and so does a plain terminal on a machine without the app),
  but it is hidden, and typed inside an enso terminal it refuses. `ENSO_NEST=1 enso attach <t>` nests anyway.
- `enso show <t>` asks the Enso app to bring that terminal's tab forward. It sets the label `enso.show` on the
  terminal; the app follows `enso events`, selects the tab and removes the label, and `show` reports that. If
  nothing removes it within three seconds, `show` takes the label back and says the app did not answer. A
  terminal whose name does not start with `enso-` is not one of Enso's tabs, and `show` says so.

One part is on whatever the feature says, because it is a bug fix: the core refuses an attach that would close
a ring. A viewer remembers the terminal it runs in, and `terminal.attach` walks who already shows whom.

`cargo test --all-features` runs upstream's suite as upstream wrote it. Plain `cargo test` also fails
upstream's tests of the picker and of `attach` inside a terminal, as it should; `tests/enso.rs` covers what
replaces them.

SSH machines (`enso machine add`, `--on`, `--via`) are kept whole.

The network is switched off where it starts, not compiled out: iroh and its dependencies are still built and
linked. Its types run through a dozen upstream files (the API schema, machines, remote lines), so removing it
from the build would mean about forty `cfg`s in upstream code, each one a future merge conflict. If the binary
size or build time starts to matter, that is the next step.

## Build and run

`mise.toml` pins Rust 1.95.0 and Zig 0.16.0, and sends build output to `~/Library/Caches/enso-server/target`.
That last part matters when the checkout is under `~/Documents`: macOS holds a core or holder started from a
privacy-protected folder until someone answers a Files prompt, so a build there can't start terminals.

```sh
git submodule update --init --depth 1 vendor/ghostty
mise install
mise exec -- cargo build
ln -sfn enso-server ~/Library/Caches/enso-server/target/debug/enso
mise exec -- cargo test --all-features   # upstream's whole suite, on scratch sessions under /var/tmp
```

Plain `cargo test` tests the build as shipped: the network tests are skipped and the tests that download a
release fail, as they should with `releases` off. Run tests from a checkout outside `~/Documents` too, or macOS
asks for folder access for every freshly built binary.

The version in `crates/herdr-core/Cargo.toml` is Enso Server's own. The Enso app replaces an installed server
only with a higher version, so every change that should reach people raises it. On a merge keep ours when it is
higher, otherwise take upstream's plus one; then `ENSO_UPDATE_SCHEMA=1 cargo test -p enso-server --test m0`.

There is no installer, update channel or release yet, and GitHub Actions is disabled on the fork (upstream's
workflows are still in `.github`, renamed like everything else but never run).

Try it without touching your real session (see the traps in `AGENTS.md`: a core started from a shell keeps
that shell's environment):

```sh
export ENSO_SESSION=scratch XDG_STATE_HOME=/var/tmp/enso-scratch/state XDG_CONFIG_HOME=/var/tmp/enso-scratch/config
enso run --bg --name demo -- sh
enso ls
enso read demo
enso server stop
```

## Merging upstream

```sh
scripts/enso-merge-upstream
```

Remotes: `origin` is this fork, `upstream` is herdrdev/herdr-core (fetch only; its push URL is disabled).

The names differ on about 1,900 lines, so merging `upstream/master` directly would conflict wherever upstream
touches one. Instead the branch **`upstream-enso`** mirrors upstream with only `scripts/enso-rebrand` (and
`cargo fmt`) applied, one commit per sync, never edited by hand. The script fetches upstream, adds the next
mirror commit, and merges that branch. Both sides then already agree on every name, so the only conflicts left
are real ones: upstream changed a line this fork edited by hand. Those are few:

- the gate lines above, and `mod enso;` in `lib.rs`. In `cli.rs` they include the hidden `Attach`, the `Show`
  command and its row in `COMMANDS`; in `viewers.rs` one more field, `Viewer::from`;
- one sentence in `src/SKILL.md` (it names `enso show` beside `enso attach`), one example line each in
  `docs/machines.md` and `docs/templates.md` (they named `enso attach`, which the docs test no longer knows),
  and `docs/commands.md`, which is generated: after a merge run `sh scripts/docs.sh --write`;
- the `[features]` and `[[test]]` blocks in `crates/herdr-core/Cargo.toml`; `tests/enso.rs` is ours alone;
- `README.md`, which is the fork's own short one (`.gitattributes` makes a merge keep it; read upstream's
  README on GitHub for the full tour);
- the input loop of `attach.rs` and `console` in `platform/unix.rs`: a resize wakes the loop (SIGWINCH and a
  socket pair) instead of waiting for its 100 ms look, and a lone Esc is held 10 ms, not 50, unless the attach
  runs over ssh. Neither is about Enso; offer both upstream, and drop ours if it takes them;
- (hand-written text in renamed files must say `herdrdev/herdr-core`, never the bare upstream name: the rename
  script would rewrite it. `scripts/enso-rebrand && git diff --exit-code` on `master` must print nothing.)
- `distribution/macos-Info.plist` (the icon key and the Desktop, Documents and Downloads reasons are our own
  wording) and the icon lines in `scripts/mac-bundle`; `distribution/macos-icon.icns` is ours alone;
- the Apple team in the bundle's signature rule: ours, `HFXABN57R2`, in `platform/macos_bundle.rs`,
  `distribution/install.sh` and `docs/security.md`. Without it the server refuses a bundle signed for an Enso
  release. This is a name like the others and should become a line in `scripts/enso-rebrand` at the next sync;
- one number in `tests/settings.rs` (the longest session name that fits a socket path: the new name is a byte longer).

After a merge: update the submodule if `vendor/ghostty` moved, build, run the tests. If upstream added a new
way into the network, systemd or the release service, gate it the same way. If upstream introduces a new name
the script doesn't know (a new bundle id, a new prefix), add a line to `scripts/enso-rebrand`, delete the
`upstream-enso` branch's last commit, and run the merge script again.

Push both branches: `git push origin master upstream-enso`.

## Later: the same Ghostty as Enso

Enso's GhosttyKit is built from Ghostty main with Zig 0.16. `vendor/ghostty` here is upstream's pin
(`1e5cdb86`, 11 Oct 2026), also built with Zig 0.16, so the toolchain already matches. Pinning both to one commit
would take:

1. `git -C vendor/ghostty fetch --depth 1 origin <enso's commit> && git -C vendor/ghostty checkout FETCH_HEAD`,
   then commit the submodule pointer.
2. Build. `crates/ghostty-vt` binds a small part of libghostty-vt's C API by hand (`src/lib.rs`, about 900
   lines) and passes `-Demit-lib-vt` to Ghostty's `build.zig`; if either moved between the two commits, fix the
   binding there. This is the only real risk.
3. `scripts/notices` to refresh `THIRD-PARTY-NOTICES` (a test fails when it is stale), then the whole suite:
   the relay and screen tests are what notice a changed terminal.
4. From then on the submodule pointer is a hand edit: each upstream Ghostty bump conflicts on it, and the answer
   is to keep ours, or move both Enso and this repo together.
