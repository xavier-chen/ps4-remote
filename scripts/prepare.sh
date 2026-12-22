#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p .deps
src=.deps/chiaki-ng
revision=f30da0aaeb96fc0026cc03683153f682352e7d7c
if [[ ! -d "$src/.git" ]]; then
    git clone --depth 1 --branch v1.10.1 https://github.com/chiaki-ng/chiaki-ng.git "$src"
fi
[[ "$(git -C "$src" rev-parse HEAD)" == "$revision" ]] || { echo "Unexpected chiaki-ng revision" >&2; exit 1; }
git -C "$src" submodule update --init --depth 1 --jobs 3 third-party/{gf-complete,jerasure,nanopb}
