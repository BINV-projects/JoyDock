#!/bin/bash
# Собирает программу и установщик dist/JoyDock-Setup.exe
set -e; cd "$(dirname "$0")"; ./build.sh
V=$(sed -n 's/^version = "\(.*\)"/\1/p' src-tauri/Cargo.toml | head -1); R=src-tauri/target/x86_64-pc-windows-gnu/release
rm -rf dist/files; mkdir -p dist/files; cp $R/JoyDock.exe $R/WebView2Loader.dll src-tauri/icons/icon.ico installer/Лицензии.txt dist/files/
makensis -V2 -INPUTCHARSET UTF8 -DVERSION=$V -DSRC="$PWD/dist/files" -DOUT="$PWD/dist/JoyDock-Setup.exe" installer/joydock.nsi
ls -la dist/JoyDock-Setup.exe; # описание версии для сервера обновлений; текст «что нового» берётся из whatsnew.txt
python3 - "$V" <<'PY'
import hashlib, json, sys
json.dump({"version": sys.argv[1], "sha256": hashlib.sha256(open("dist/JoyDock-Setup.exe", "rb").read()).hexdigest(), "notes": open("whatsnew.txt", encoding="utf-8").read().strip()}, open("dist/latest.json", "w", encoding="utf-8"), ensure_ascii=False, indent=1)
PY
cat dist/latest.json
