#!/usr/bin/env bash
# Ubuntu 24.04 does not package gtk4-layer-shell; build it from source.
# Installs both the shared and the static library under /usr/local.
set -euxo pipefail
# The commit, not just the tag: a tag can be moved, and this gets installed
# as root.
version=v1.3.0
commit=1c963c51514581c41b9bdae08cdf69171265cdda
sudo apt-get update
sudo apt-get install -y libgtk-4-dev libwayland-dev wayland-protocols meson ninja-build
git clone --depth 1 --branch "$version" https://github.com/wmww/gtk4-layer-shell /tmp/gtk4-layer-shell
cd /tmp/gtk4-layer-shell
test "$(git rev-parse HEAD)" = "$commit"
meson setup build --prefix=/usr/local -Ddefault_library=both -Dintrospection=false -Dvapi=false -Dexamples=false -Ddocs=false -Dtests=false
ninja -C build
sudo ninja -C build install
sudo ldconfig
