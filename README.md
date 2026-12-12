# Enso Server

The background process behind [Enso](https://github.com/amanfromsolan/enso) tabs. It runs programs in terminals,
keeps them alive when the app quits, and relays their output to whoever is looking.

The binary is `enso-server`; the command is `enso`.

```sh
enso run --bg --name demo -- sh    # start a program in a terminal that stays
enso ls                            # what is running
enso attach demo                   # take it over; ctrl+\ detaches
```

`enso --help` lists everything.

## Build

Needs Rust 1.95 and Zig 0.16 (`mise install` gets both).

```sh
git submodule update --init --depth 1 vendor/ghostty
mise exec -- cargo build
```

There is no installer or release yet.

## More

- [ENSO.md](ENSO.md): what this fork changes, how to test it, and how upstream is merged.
- [docs/](docs): commands, machines over SSH, templates, security.
- [schema/](schema): the API, for building a client.

## Credit

Enso Server is a fork of [herdrdev/herdr-core](https://github.com/herdrdev/herdr-core), Apache-2.0. See
[NOTICE](NOTICE) and [LICENSE](LICENSE).
