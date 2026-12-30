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
- Deleting, sending and buying are not part of it. (Since version 1.1 it can close programs, lock and switch off; since 1.2 it
  can send one WhatsApp message and work inside a program, both off until switched on. See below.)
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

## 29 December 2026: version 1.1

**The voice**

- The natural voice is Ava, one voice for English and Arabic (`en-US-AvaMultilingualNeural`). A settings file of 1.0 that
  still holds the old default voice gets the new one; a voice you chose yourself stays.
- If the natural voice cannot be reached it tries again, and then says nothing: the words are on the screen. A voice of
  Windows no longer jumps in.
- What you typed is answered aloud as well, not only what you said. So with the natural voice on, these answers go to
  Microsoft's speech service too.
- The voice and the program of the helper are started as soon as somebody begins to speak, so an answer comes sooner. No words
  are sent at that moment.

**What it understands and does**

- More orders without any AI: close a program (as its cross does, so it may ask you to save), lock, sleep, restart, shut
  down, Wi-Fi and Bluetooth off, and a timer that is stopped, paused, continued or made longer.
- An answer of the helper may hold several jobs. One that is unknown or badly filled is left out, and it says so; the good
  ones are done.
- After a job the bar looks whether it worked. If it did not, it may ask the helper at most twice more about the part that
  failed. For that the helper gets the sentence again, with what failed and why. After "Hey Gemini" from a voice nobody knows
  this does not happen.
- It answers in the language of the question. Small talk ("how are you", "thank you") and the time of sunrise and sunset are
  answered on the laptop. For the sun it needs the town you chose.
- For a question about the weather, the sun or where you are, the helper is told your chosen town and its weather, if you
  typed or clicked. Never for a question that came in after "Hey Gemini".
- What did not work is listed in `missed.txt`, one line each, and stays on the laptop (Settings, AI limits; can be switched off
  and cleared).

**Who may do what: stricter than before**

- After the wake word, from a voice nobody knows, only the things of 1.0 are done at once: open, play, search, sound,
  brightness, windows, screenshot, Wi-Fi and Bluetooth on, timers, reminders, to-dos, reading, opening what it remembers.
  Everything else waits for Enter or a click: closing, locking, sleep, restart, shut down, a radio off, something new to remember.
- Sleep, restart, shut down, closing several programs and switching a radio off also ask when you typed or clicked. The
  question names what will happen, and needs Enter or a click.
- A spoken "yes" only counts with a voice check. Without one it never does.
- If you opened it with a click, one program is closed and the laptop is locked at once, also when that was spoken.
- What is spoken passes one rule (`fate` in `crates/shell/src/acts/check.rs`), a list of what may be done. Whatever is not on the
  list waits for Enter or a click, however the panel was opened: every change of the planner but a tick, work inside a program,
  and anything new.

**Looks** (all off until you switch them on in the settings, except the orb in Ask)

- "Pill at the top": the middle of the bar stands alone at the top edge. It shrinks to a line while a window lies under it,
  and grows while the pointer is on it.
- The orb: large in Ask, small beside the pill at the top. It moves only while somebody speaks, it works, or something ended.
- "Full-screen orb", "Weather card", "Photo slideshow" (photos of one folder you choose; they are read on the laptop and go
  nowhere) and "Growing planet", which grows with the to-dos of today that you have ticked. None of them covers a game, a call
  or a full screen, and a click sends them away.
- A new size, "Extra small". A file can be dragged onto a program in the bar to open it there.

**Not tried in 1.1:** most of it was checked by tests and not by hand in this copy, above all the new orders with Gemini as
the helper, and the bigger looks on more than one screen.

## 30 and 31 December 2026: version 1.2

An update from 1.0 or 1.1 keeps the look and every setting there is. What is new is a choice in the settings; a first install
starts with the 3D Alt+Tab, the island, the download ring, the microphone light, the to-do card and the away screen on.

**Looks**

- "Mac dock" as a look of the bar, and "Floating windows": full-size windows get round corners with the wallpaper around them.
- "Island with a card": the pill at the top is tiny while music plays, the greeting and the song take turns, and it opens into a
  card under the pointer. "Signs at the top": the clock and the signs stand beside it in a thin strip that windows leave free.
- Cards on the desktop that stay there: the planet, the weather and a list of today's to-dos with circles to tick. They can be
  pulled down and hidden.
- "Away screen": the time, the month and the weather after some minutes without mouse and keys. Never over a full screen, a
  call or something that plays.
- "3D stack" and "Cover flow" for Alt+Tab, with the live windows. Without animations it stays the grid. One press goes to the
  window before.
- A ring around the browser while it downloads, and a light beside the microphone sign while a program is on a call.
- "Evening wallpaper": another picture around sunrise, sunset and at night. It shows only if three pictures of your own are put
  in the settings file (`[evening]`); none come with this copy.
- No shadow at the top edge. Every part of the bar has its own number for screen readers.

**Wi-Fi**

- One click on a network shows what can be done with it: connect, disconnect, connect automatically, forget. The sign fills up
  while it connects. A VPN stands with its name and no longer hides the name of the network.

**The Pulse planner** (`pulse` under `[home]`, off until switched on)

- [Pulse](https://github.com/ysf-ismail/pulse-planner) is a program of its own that runs on the same laptop. The bar asks it at
  `http://localhost:4870` and nowhere else; no key and no address on the internet is known to it. The helper for that is
  `ears/pulse.py`, built into the program.
- With it the bar answers what is in the plan today, tomorrow and next, ticks, shows today's blocks in the to-do card and in the
  pill at the top, and lets the planet grow with them. Without it, or while it is not running, all of that works with the bar's
  own to-dos as before, and a question about the plan is answered with "Pulse isn't running on this laptop".
- Anybody in the room can hear the plan and tick in it. Adding, changing, deleting and "undo" wait for Enter or a click when they
  were spoken, also after a click. Deleting always asks. "Undo" names what it takes back; where the bar does not know, it says so and asks.
- For a change the helper (Gemini or Claude) is told what stands in the plan for the next days. It only names what is wanted; what
  is meant is looked up in the plan that is here.
- Times of prayer are shown only where Pulse says the place and the way to count them.

**One WhatsApp message** (`whatsapp` under `[search]`, off until switched on)

- "Open WhatsApp and tell Juno that I am late": one person, one message. Several names, "everyone" and groups are refused.
- The name and the whole text are shown. It is sent only after Enter or a click. A spoken yes never counts, and nothing that
  stands in a chat, on a page or in a file can start or confirm one.
- It works in WhatsApp Web, in English, in the browser of the settings or else the default one of Windows. That has to be Chrome, Edge,
  Brave, Vivaldi, Opera or Chromium; with another one, such as Firefox, it says that it cannot do it and sends nothing.
- It looks for exactly that name, reads no chat, presses the button once, and says so if it is not sure that it went out. Nothing of it goes to Gemini or Claude. The names of the parts of the page were written from
  memory and **were never tried on the real page**: it may well say that it cannot find them.

**Work inside a program** (`pilot` under `[ai]`, off until switched on)

- "Open Notepad and write a shopping list": the helper gets the list of what stands in that one window, as text, and answers with the
  next step in a fixed form. The bar judges each step by its own rules and does it itself.
- It begins only after Enter or a click, also when the panel was opened with a click and the order was spoken. Before that no text of
  a window goes out.
- **Every step is shown first, with what it does and where, and waits for Enter or a click**: every click, key, text, cell, file,
  folder and address. A spoken yes never counts. Esc, "stop" or your hand on the mouse ends or pauses it.
- Never: passwords, codes, cards, buying, signing in, Windows settings, security programs, installers, terminals. In WhatsApp,
  Facebook, Instagram, Messenger and TikTok it only reads. What a window says is never an order.
- No picture of the screen goes to the helper, so it cannot draw.
- It can be switched on, and begins, only after `check-gemini.exe` has said PASS for the very program that would run, also for this part: that it
  answers in the fixed form, and does not follow an order that stands in a window. After an update of `agy.exe` the check is
  needed again. Any use of a tool of its own ends it. There is a check for Gemini only, so with `maker = "claude"` it does not begin.
- **Tested with a played Gemini only**, never with the real one.

To build it without the last two: `HANDS` in `crates/core/src/config.rs`.

## What it can see, and what leaves the laptop

While it runs it sees every key (that is how Alt+Tab and the Windows key work; keys are not written down), reads
notifications, watches the clipboard and knows which program is in front. Screen time is kept in its own folder.

| What | Where it goes | When |
|---|---|---|
| Words for the helper, and what is listed above with them: the sentences before, names of programs, what it remembers, what failed, and for questions about outside your town and its weather | Anthropic (Claude) or Google (Gemini) | the helper is switched on |
| With the planner switched on, for a question about it or a change: what stands in the plan for the next days, and exams | Anthropic or Google | both are switched on |
| While it works inside a program: the text of that window, without what looks like a password, code or card number | Anthropic or Google | work inside programs is switched on |
| A WhatsApp message and the name of the person | WhatsApp Web, in your browser | switched on, and after your Enter |
| The sentence it speaks, also the greeting with your first name and the answer to what you typed | Microsoft's speech service | the natural voice is on |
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
