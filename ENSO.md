# Enso Server

A light fork of [herdr-core](https://github.com/herdrdev/herdr-core): the background process that will sit
behind every Enso tab. It runs programs in terminals, keeps them alive, and relays their bytes to viewers.

The fork changes two things and nothing else: the **names**, so it can never meet a real herdr-core install,
and a few **parts switched off**. Both are built so that merging upstream stays cheap.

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

Upstream's files all stay. Four Cargo features, off by default, decide what can start; the switches are in
[`crates/herdr-core/src/enso.rs`](crates/herdr-core/src/enso.rs), and `grep -rn 'crate::enso::' crates` finds
each place one is read (seven lines in six upstream files).

| Feature | Off means |
|---|---|
| `network` | Herdr's encrypted device network (iroh, relays, Herdr Cloud). The core never opens an endpoint; `enso login`, `join`, `invite`, `network` and the `network.login.start` call refuse; `network` is not in the features a core reports. Its integration tests need the feature. |
| `systemd` | On Linux the core and holders start as plain detached processes, not systemd user services, and nothing turns on lingering. |
| `releases` | Nothing is downloaded from upstream's release service: `enso update` needs `--from <file>`, and `enso machine add` can only copy this build to a machine of the same kind. |
| `windows` | Building for Windows stops with an error. |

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

There is no installer, update channel or release yet, and GitHub Actions is disabled on the fork (upstream's
workflows are still in `.github`, renamed like everything else but never run).

Try it without touching your real session (see the traps in `AGENTS.md`: a core started from a shell keeps
that shell's environment):

```sh
export ENSO_SESSION=scratch XDG_STATE_HOME=/var/tmp/enso-scratch/state XDG_CONFIG_HOME=/var/tmp/enso-scratch/config
enso run --bg --name demo -- sh
enso ls
enso attach demo      # ctrl+\ detaches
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

- the seven gate lines above, and `mod enso;` in `lib.rs`;
- the `[features]` and `[[test]]` blocks in `crates/herdr-core/Cargo.toml`;
- `README.md`, which is the fork's own short one (`.gitattributes` makes a merge keep it; read upstream's
  README on GitHub for the full tour);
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
