#!/bin/sh
# Builds a release binary into ~/.local/bin (replacing any older one), then
# restarts the core the planned way so running terminals pick up the new build
# (never handing this shell's environment to a core it has to start).
set -eu
cd "$(dirname "$0")/.."
nice -n 10 cargo build --locked --release
bin="${ENSO_INSTALL_DIR:-$HOME/.local/bin}"
mkdir -p "$bin"
if [ "$(uname -s)" = Darwin ]; then
  app="target/release/Enso Server.app"
  rm -rf "$app"
  sh scripts/mac-bundle target/release/enso-server "$app"
  bash scripts/mac-sign "$app"
  "$app/Contents/MacOS/enso-server" --enso-install-bundle "$app/Contents/MacOS/enso-server" "$bin/enso-server"
else
  install -m 755 target/release/enso-server "$bin/enso-server.new"
  mv -f "$bin/enso-server.new" "$bin/enso-server"
fi
[ -e "$bin/enso" ] || [ -L "$bin/enso" ] || ln -s enso-server "$bin/enso"
sh scripts/restart-core.sh "$bin/enso-server"
