# What this copy changes

Smooth Voice Helper is a changed copy of Smooth 0.4.1, a bar for Windows 11 that works with Claude or with Gemini.
The original is https://github.com/fursonek/smooth, commit `11af35512a66ec38f15ce5f413b7e8e4745d14c4`
(25 December 2026), under GPL-3.0. This copy is under the same licence, and what differs is listed here with its date.

Google, Gemini and Antigravity are trademarks of Google LLC. This project is not connected with Google.

## 25 December 2026: the bar itself

- **It never updates itself.** By default it asks GitHub for no new version and exchanges no file of its own.
- **What is copied is gone when it ends.** Texts and login codes stay in memory. Copied pictures are files in its data
  folder while it runs. Only what was pinned stays.
- **The keyboard language is on the bar** (EN / ع), and a click changes it.
- **A Claude island** shows how many chats wait or are at work.
- **Arabic:** right-to-left lines, caret and marking in the right place, a search that ignores hamza and tashkeel and
  understands an English name typed on the Arabic keyboard, and login codes in Arabic messages.
- **Safety:** the taskbar is only hidden while a guard process is really there; a copy that hangs is ended; after three
  crashes within an hour it is not started again; Restart, Shut down, Sign out and End task ask first.
- Full-screen Minecraft counts as a game, and everything steps aside.

## 26 December 2026: looks

- Clearer glass in the colour of the wallpaper, five islands to begin with, longer and softer springs.
- Two looks for the bar (`look` under `[bar]`): `clear`, dark green glass, and `heart`, a green middle with quiet islands.
- "Behind the bar" in Appearance: a dark strip, the colours of the window above, or the wallpaper.
- Back, pause and next in the middle while something plays. A soft light under a program that is starting.
- Messages wait in a row instead of pushing each other out, and a click only counts for the one that was there long
  enough to be read.
- It says "Good evening" late in the evening, never "Good night". A corner at the far bottom right shows the desktop.
- Less work for the processor and less memory while nothing is open.
- A low battery and new headphones say something once. The pill says which chat of Claude waits.

## 26 December 2026: Ask, by hand and by voice

- A click on the greeting opens a small panel. Type or say what you want: programs, web sites, folders, pages of
  Windows settings, windows, files, in English and in Arabic.
- **Several orders in one sentence:** play a song in Spotify or on YouTube, search, pause, skip, loudness, brightness,
  timers, reminders and alarms, to-dos, screenshots, arranging windows. A row says what will happen. If a part is not
  understood, nothing is done.
- Locking, switching off, deleting, sending and buying are not part of it.
- **Speech on the laptop.** With `ears.py` next to the program (Python with faster-whisper), any spoken sentence is
  written down on the laptop; nothing is recorded or sent for that. Without it the speech engine of Windows knows the
  names of programs.
- **A wake word, off by default** ("Hey Claude" or "Hey Gemini"). It needs a wake word file in `wake/` next to the
  program. The microphone then stays open, except in full-screen games, in calls, while the screen is off or locked and
  while the bar speaks. The small microphone on the bar switches it.
- **An optional voice check**, used only if someone adds their own voice files, which are not part of this copy. With
  them only that voice is obeyed after the wake word. It is no security lock: a recording would pass.
- **Without a voice check anybody's voice counts.** Whoever says the wake word, a film too, can have it open programs,
  play, search, change sound and brightness, move windows, take a screenshot, switch Wi-Fi or Bluetooth on, set timers,
  reminders and to-dos, hear your next appointment, and open what you told it to remember.
- **Reminders and alarms** are on the disk before it says that it will remind. Nothing sounds while the laptop sleeps.
- **Answers out loud**, off by default: a voice of Windows, or a natural voice over the speech service of Microsoft.

## 26 December 2026: a helper for what the bar does not understand

Off until it is switched on (Settings, AI limits).

- A sentence the bar cannot answer itself can go to Claude on your own account, with up to three sentences before it,
  the time, names of open and installed programs and what you told it to remember. A typed sentence waits for Enter.
- What comes back can only be something the bar can do anyway, and the row says it before it happens.
- A second switch lets it work on a longer job in one chosen folder: it reads there and searches the web, and it
  cannot write, run or send anything. Files whose names speak of passwords or keys stay closed.
- With Claude only: words can be handed to another chat, after a click.
- What it was told to remember is a text file that the settings open and clear.

## 27 December 2026

- **Gemini in Claude's place** (`maker = "gemini"` under `[ai]`): Antigravity CLI (`agy`) of Google, under your own
  sign-in. It is called "Hey Gemini" then, its texts say Gemini, and it cannot pass words to a chat.
- Gemini may not write, run commands, use MCP or read web addresses, and the quick half reads no files. It is not
  started in a folder that brings its own hooks, plugins or servers.
- `check-gemini.exe` tells whether `agy` is there, signed in, answering and locked. It ends with 0 (all lines PASS),
  1 (a line says FAIL) or 2 (it could not be tried; also if Gemini touched no forbidden tool, so that no rule was asked). Its test sentences go to Google.
- **Answer anyone** (`anyone` under `[ai]`, off by default), for Gemini without a voice check: a question or a request
  heard after "Hey Gemini" goes out without Enter, whoever said it, and the answer is spoken. What the answer wants to
  do still waits for Enter. The wake word can be heard by mistake, so words said in the room can reach Google.
- Where such a question is not sent, the bar says "Press Enter and I will ask Gemini".
- Saying only the wake word gets a spoken greeting (`greet` and `call_me` under `[speech]`).
- The wheel over the sound goes faster when turned fast; over a program it goes through its windows. The middle button
  on the pill pauses, on the sound sign it mutes.
- A purple cover or wallpaper no longer turns the bar purple. Quick settings always say who has the microphone.
- The settings pages and the first window say what goes online.

## What it can see, and what leaves the laptop

While it runs it sees every key (that is how Alt+Tab and the Windows key work; keys are not written down), reads
notifications, watches the clipboard and knows which program is in front. Screen time is kept in its own folder.

| What | Where it goes | When |
|---|---|---|
| Words for the helper, and what is listed above with them | Anthropic (Claude) or Google (Gemini) | the helper is switched on |
| The sentence it speaks, also the greeting with your first name | Microsoft's speech service | the natural voice is on |
| A song asked for on YouTube | youtube.com | you ask for it |
| A town you search for, then its weather | open-meteo.com | you choose a town |
| Calendar addresses, a GitHub name, an address for limits | those addresses | you type them in |
| Web searches and links | your browser | you choose them |

The speech to text runs on the laptop. The sound of the microphone does not leave it.

## Building

The two programs are built for the GNU target of Windows with Rust 1.101.0; no tools of Microsoft are needed.
In the folder of the source, with Python 3 and rustup:

```
rustup toolchain install 1.101.0-x86_64-pc-windows-gnu
python -X utf8 tools/build.py test
```

It runs the tests and leaves `smooth.exe`, `check-gemini.exe`, `ears.py` and `speak.py` in `dist/`. `check-gemini.exe`
is the example `gemini` of `crates/platform`. `tools/resources.py` adds the icon, and `tools/shim` holds two small
helpers the GNU tools need (why is written in them). `ld.exe` of these is put into the `gcc-ld` folder of that
toolchain. `python tools/licences.py` writes `THIRD-PARTY-LICENSES.txt`.

## Getting the Windows taskbar back

1. Right-click the bar, Quit, or `smooth.exe --quit`.
2. `smooth.exe --restore`.
3. With the setup: `Bring my taskbar back.cmd`, which needs nothing of this program.
