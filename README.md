# Smooth Voice Helper

A bar for Windows 11 that takes the place of the taskbar and the Start menu. Say **"Hey Gemini"** and it opens programs,
plays songs, sets timers and answers out loud. It works with Gemini, with **your own** Google login.
It is a changed copy of [Smooth](https://github.com/fursonek/smooth) (GPL-3.0). It was changed on 25, 26, 27 and 29 December
2026; `OUR-CHANGES.md` says what. This is version **1.1**.

**You need:** Windows 11 on a 64 bit laptop (Intel or AMD) with 4 GB free, internet, a microphone, and a Google account with
Google AI Pro or any plan that the Antigravity CLI accepts.

## Install

1. Open [the newest release](https://github.com/ysf-ismail/smooth-voice-helper/releases/latest) and download `Smooth-Voice-Helper.zip`.
2. Check the file: open PowerShell in your Downloads folder, run `Get-FileHash Smooth-Voice-Helper.zip` and compare with
   the checksum on the release page. If it is different, do not use the file.
3. Right click the zip file, **Extract All**.
4. In the new folder, double click **Install Hey Gemini**. The program has no paid signature, so Windows probably says
   "Windows protected your PC". Only if the checksum fits: **More info**, then **Run anyway**. This happens twice, and the
   setup tells you before the second time.
5. Read what it will download and change, type `yes`, type your first name, and sign in when your browser opens.
6. The setup checks Gemini at the end and switches it on only if every line says PASS. Wait for **DONE**.

If it stops, it says at which step and why. Start it again and it goes on. **Check Gemini** runs the check again later.
If Windows blocks it completely (Smart App Control), leave that protection on: this program is then not for your laptop.

## You have 1.0 already

Do the same steps with the new zip. Do not remove the old version first. The setup sees it and makes an update of it:

- Your settings, name, to-dos, notes, what it remembers and your Google login stay. It does not ask for your name again.
- The bar closes for a minute or two. Your normal taskbar is there in that time.
- If a step fails, it says why, puts the old version back and starts it again.
- It downloads nothing that is there already.
- Gemini is off until the check has said PASS for the new version. If you had switched Gemini off yourself, it stays off.

If the setup of 1.0 stopped at step 5 with "was fetched, but it is not found": that was a fault of 1.0. Start the new setup,
it goes on from there.

## New in 1.1

- One natural voice for English and Arabic. If it cannot be reached the bar tries again and then stays silent; no robot
  voice jumps in. What you type is answered aloud too.
- More that it does by itself: "Close Notepad", "Lock the computer", "Stop the timer", "Turn off Wi-Fi", "When is the sunset?"
- Several jobs in one sentence. What it cannot do it leaves out, and says so. It looks whether a job worked.
- In **Settings**, off until you want them: the pill at the top of the screen, an orb over the whole screen while it listens, a weather
  card, a slideshow of your own photos, and a planet that grows with the to-dos you tick today.
- Drag a file onto a program in the bar to open it there.

## Try these

Say "Hey Gemini" first: "Open Spotify", "Play Blinding Lights", "Volume 30", "Set a timer for 10 minutes",
"Remind me at 5 to call home", "Add milk to my to-do list", "Take a screenshot of the top right",
"Put Discord on the left and Edge on the right", "Why is the sky blue?"

Say only "Hey Gemini" and it greets you and waits. You can also click the pill in the middle and type. Typed or after a
click it also closes programs, locks, sleeps, restarts and shuts down.

## It listens to everybody

It does not know your voice. Anybody in the room, or a video, can say "Hey Gemini" and make it open programs, play, search,
change sound and brightness, move windows, take a screenshot, switch Wi-Fi or Bluetooth on, set timers, reminders and
to-dos, read out your next appointment, and open what you told it to remember. With Gemini on, a question it cannot answer itself goes to Google and the answer
is spoken; what you told it to remember, and what you typed or asked after a click, do not go along then. It does not send messages, buy,
delete or install anything.

After "Hey Gemini", whatever an answer of Gemini wants to do waits for your Enter. So does everything else that is not in the
list above: closing a program, locking, sleep, restart, shut down, Wi-Fi or Bluetooth off, something new to remember.
A spoken "yes" is never enough, because it could be anybody's.

If you opened it with a click, clear things are done at once (open, play, search, volume, windows, a screenshot, closing one
program, locking), so close it when others are talking. Sleep, restart, shut down, closing several programs and switching
Wi-Fi or Bluetooth off still ask first.

It sometimes wakes up by mistake. Measured with recordings: about once in one and a half hours of talking. It hears its
name in 96 of 100 tries in a quiet room, and in 63 with a song as loud as the voice.

## What it sees on your laptop

It takes the place of the taskbar, so while it runs it sees every key (Alt+Tab and the Windows key need that; keys are not
written down), reads your notifications and knows which program is in front. It counts how long you use each program and
remembers what you copy; what a password manager marks as secret is left out. All of that stays on your laptop.
In **Settings**, **Privacy** you can switch off that it remembers what you copy. The rest belongs to the bar while it runs.

## Turn it off, or remove it

- **Off and on:** "Hey Gemini on - off" on the Desktop.
- **Only the microphone:** right click the bar, **Settings**, **Start and search**, **Listen for "Hey Gemini"**.
- **Only Gemini:** right click the bar, **Settings**, **AI limits**, **Let Gemini help with what this laptop does not understand**.
- **Remove it:** Windows **Settings**, **Apps**, **Installed apps**, **Smooth Voice Helper**, or "Remove Hey Gemini" in the
  extracted folder. Python, the Visual C++ runtime and the Antigravity CLI stay, because other programs may use them. Your own settings, notes
  and to-dos stay too, in `%LOCALAPPDATA%\Smooth`: delete that folder yourself if you do not want them.
- **The taskbar is missing:** "Bring my taskbar back" on the Desktop. Windows may ask once whether to run it: **More info**,
  **Run anyway**, or **Open**.

## What leaves your laptop

| What | Where it goes |
|---|---|
| With Gemini on, what the bar cannot answer itself: that sentence, the day and time, and names of your programs that fit it. If you typed it, clicked first or pressed Enter: also up to three sentences before it, the programs that are open, what you told it to remember, for a question about the weather or the sun your chosen town and its weather, and if a job did not work, what failed (at most two more times) | Google, under your own login. Google may use it to improve its products, unless you switch that off in your account |
| Only if you switch on longer jobs and choose a folder: what Gemini reads there, and what it searches for | Google, the same way |
| The sentences it says out loud, also the answers to what you typed; and the greeting with your first name, soon after it starts. A slow answer is asked for up to three times | the speech service of Microsoft Edge |
| The song or video you ask for, when it plays on YouTube | youtube.com |
| What you ask it to search for | the search engine, in your browser |
| The weather, for the town you choose | open-meteo.com |
| Calendar addresses, a GitHub name or a limits address, only if you type one in | those sites |
| The sound of your microphone | nowhere. It is turned into words on your laptop, and not kept |
| Your photos for the slideshow, and the list of what did not work (**Settings**, **AI limits**) | nowhere |

Use only your own Google login, on your own laptop, and do not share it. That is Google's rule.

## Not tested yet

- With the real Gemini. That is what the check is for.
- On other laptops than the one it was built on.
- The update from 1.0 was tried in made-up folders with everything that can go wrong in them, not on a second laptop.
- The new looks on more than one screen.

## Licence, changes, building

GPL-3.0, see `LICENSE`. The licences of the libraries built into the programs are in `THIRD-PARTY-LICENSES.txt`;
of one part, the start-up code of MinGW-w64, it names only the place of its licence.
The whole source: https://github.com/ysf-ismail/smooth-voice-helper. What was changed, when, and how to build it: `OUR-CHANGES.md`.

The pictures of the orb were made with the orb of [Ultron](https://github.com/codeWithNitish01/OpenUltron) (Apache-2.0), see
`THIRD-PARTY-LICENSES.txt`.

The speech models and packages are downloaded from their own makers, each under its own licence: faster-whisper and
CTranslate2 (MIT), the Whisper models of OpenAI (MIT), ONNX Runtime (MIT), edge-tts (LGPL-3.0). Two small files that turn
sound into numbers for the name come from [openWakeWord](https://github.com/dscripka/openWakeWord), whose own page says what
they may be used for (part of it is not for commercial use). They are not in this package.

Google, Gemini and Antigravity are trademarks of Google LLC. This project is not connected with Google.
