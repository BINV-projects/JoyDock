#!/bin/bash
# Сборка под Windows из Linux (mingw-w64 + исходники std из пакета rust-1.97-src)
set -e; cd "$(dirname "$0")"; python3 sdl/prepare.py; cd src-tauri
export PATH=/usr/lib/rust-1.97/bin:$PATH RUSTC=/usr/lib/rust-1.97/bin/rustc RUSTC_BOOTSTRAP=1
/usr/lib/rust-1.97/bin/cargo build --release -Zbuild-std --target x86_64-pc-windows-gnu "$@"
