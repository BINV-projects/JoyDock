![JoyDock](docs/cover-en.png)

[Русский](README.md)

# JoyDock

JoyDock turns a Windows PC into a console. Connect a gamepad, sit on the sofa and forget about the mouse: games, programs, browser, music and the desktop itself are all controlled from the gamepad.

### [Download JoyDock](../../releases/latest)

## Features

**Games**
- Finds installed Steam, Epic Games and GOG games and puts them in one library
- Minimises a game and takes you back to where you left off
- Tracks play time, with achievements and a Favourites tab
- Party mode finds games you can play together on one PC

**Overlay over the game**
- Opens with the gamepad's centre button without minimising the game
- Music, volume, browser, Steam achievements and an on-screen clock
- Can pause the game while the overlay is open

**Screenshots and video**
- View + Y takes a screenshot, View + X records video with sound
- Separate folders for screenshots and videos

**PC control**
- Cursor and scrolling on the sticks, an on-screen keyboard with layouts
- Xbox, PlayStation, Nintendo and other gamepads
- Button and stick test, vibration, gyroscope, gamepad and headphone battery

**Music and looks**
- Your own songs and the players you added yourself
- Themes, wallpapers, intros, a calm idle mode with music, weather for your city

**New in 0.4**
- 11 languages: Russian, English, Kazakh, Ukrainian, Uzbek, Turkish, German, French, Spanish, Portuguese, Polish
- Ugu the assistant suggests what to play and how to fix a problem. It doesn't write code or create photos and videos

| Overlay | Music |
|---|---|
| ![Overlay](docs/overlay-en.png) | ![Music](docs/music-en.png) |

## Installation
1. Download `JoyDock-Setup.exe` from [Releases](../../releases/latest)
2. Run it and go through five steps; no administrator rights needed. The installer is in Russian for now
3. Connect a gamepad: JoyDock will show you what the buttons do

Requires 64-bit Windows 10 or 11.

## Good to know
- This is an early version and may have bugs. Report them in [Issues](../../issues)
- The app has no paid code signature, so Windows may show a SmartScreen warning. The installer's checksum is next to it, in `latest.json`
- If the overlay isn't visible over a game, switch the game to borderless mode
- Don't pause online games or games with anti-cheat
- The assistant needs a DeepSeek key or Ollama on your computer. With a DeepSeek key, your questions are sent to DeepSeek
- Translations were made by AI. Found a mistake? Open an issue

## For developers
Rust, Tauri 2, SDL3 and plain HTML with no frameworks. Building and releasing (in Russian): [docs/BUILD.md](docs/BUILD.md). Weather: [Open-Meteo](https://open-meteo.com).

Game and service names belong to their owners. JoyDock is not affiliated with them.
