# Smooth Voice Helper

A bar for Windows 11 that takes the place of the taskbar and the Start menu. Say **"Hey Gemini"** and it opens programs,
plays songs, sets timers and answers out loud. It works with Gemini, with **your own** Google login.
It is a changed copy of [Smooth](https://github.com/fursonek/smooth) (GPL-3.0).
It was changed on 25, 26, 27, 29, 30 and 31 December 2026; `OUR-CHANGES.md` says what. This is version **1.2**.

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

## You have 1.0 or 1.1 already

Do the same steps with the new zip. Do not remove the old version first. The setup sees it and makes an update of it:

- Your settings, your look, name, to-dos, notes, what it remembers and your Google login stay. It does not ask for your name again.
- The bar closes for a minute or two. Your normal taskbar is there in that time.
- If a step fails, it says why, puts the old version back and starts it again.
- It downloads nothing that is there already.
- Gemini is off until the check has said PASS for the new version. If you had switched Gemini off yourself, it stays off.
- What is new in the looks waits in **Settings**. The planner, WhatsApp and work inside programs are off.

If the setup of 1.0 stopped at step 5 with "was fetched, but it is not found": that was a fault of 1.0. Start the new setup,
it goes on from there.

## New in 1.2

- **Looks**, each one a choice in **Settings**: a Mac dock with floating windows, an island at the top that is tiny while music
  plays and opens into a card, the clock and signs in a thin strip beside it, Alt+Tab as a 3D stack or a cover flow, a to-do
  card on the desktop, an away screen, a ring while your browser downloads, a light while a program uses the microphone in a call.
- **Wi-Fi:** click a network to connect, disconnect, connect automatically or forget it. A VPN is shown by its name.
- **Your Pulse planner**, **WhatsApp messages** and **work inside programs**: three new switches, off until you want them. The next
  three parts are about them.

## With the Pulse planner

[Pulse](https://github.com/ysf-ismail/pulse-planner) is a planner of its own that runs on your laptop. Install it from its page,
start it, then switch on **Settings**, **Home panel**, **Pulse planner**. Then you can ask "What's next in my plan?", say
"Tick math", or "Add choir to my planner tomorrow at six". Today's blocks stand in the to-do card.

- The bar asks Pulse on this laptop only (`http://localhost:4870`). It knows no address on the internet for it.
- Anybody in the room can hear your plan and tick in it. Whatever else is **spoken** (adding, moving, renaming, deleting, "undo")
  is only shown, and waits for Enter or a click. That is so after a click on the pill too. Deleting asks once more, also when typed.
- "Undo" says what it takes back. If the bar does not know what that is, it says so and asks.
- To change the plan, Gemini is told what stands in it for the next days.
- Without Pulse everything else works as before, with the bar's own to-dos. It needs the newest version of Pulse, which also
  gives the way to count the times of prayer. If you hide the prayers in Pulse, the bar shows none.

## WhatsApp messages: one person, one message

Off until you switch on **Settings**, **Start and search**, **Send WhatsApp messages**. Then: "Open WhatsApp and tell Juno that I am late".

- It shows the name and the whole text. Nothing is sent before **you** press Enter or click. A spoken "yes" does not count,
  because it could be anybody's. Never several people, never a group.
- It works in WhatsApp Web, where you are signed in, and only in English. It reads no chat. It uses the browser that you named in
  **Settings**, or else the one Windows opens pages with. That has to be Chrome, Edge, Brave, Vivaldi, Opera or Chromium. In Firefox
  or another one it cannot do it: then it says so and sends nothing.
- **It was never tried on the real WhatsApp page.** It may say that it cannot find the chat. Look at the chat after the first ones.

## Work inside programs

Off until you switch on **Settings**, **AI limits**, **Let Gemini work inside programs**. Then: "Open Notepad and write a shopping list".

- **What it can do:** click, write and choose in one program or page that you name, and open it.
- **What goes to Google:** the text that stands in that window, for as long as it works there. No picture. What looks like a
  password, a code or a card number is left out, as far as it can be recognised. So close what is private first.
- **Anybody in the room can ask for it.** So it begins only after your Enter or a click, also if you clicked the pill before you
  spoke. Before that nothing of the window goes to Google. Then every single step is shown first, with what it does and where, and
  waits for Enter or a click too. A spoken "yes" does not count. Read the line before you press Enter. **Esc** or "stop" ends it.
- **What it never does:** passwords, codes, cards, buying, signing in, Windows settings, security programs, installers. What a
  page or a chat says is not an order for it.
- You can switch it on, and it begins, only after **Check Gemini** has said PASS on your laptop for the very program that would
  run. After an update of the Antigravity CLI, run it again. The check is about Gemini. For another helper there is none, so with
  another one (`maker` in the settings file) it does not begin at all.
- **It was tested with a played Gemini only**, not with the real one. Begin with something that does not matter.

## What came with 1.1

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
is spoken; what you told it to remember, and what you typed or asked after a click, do not go along then. If you switched the planner on, it also
reads out your plan and ticks in it. It does not buy or install anything, and by itself it sends and deletes nothing.

After "Hey Gemini", whatever an answer of Gemini wants to do waits for your Enter. So does everything else that is not in the
list above: a WhatsApp message, every step inside a program, a change of the planner, closing a program, locking, sleep, restart, shut down, Wi-Fi or Bluetooth off, something new to remember.
A spoken "yes" is never enough, because it could be anybody's.

If you opened it with a click, clear things that are spoken are done at once (open, play, search, volume, windows, a screenshot,
**closing one program, locking**), so close it when others are talking. Sleep, restart, shut down, closing several programs and
switching Wi-Fi or Bluetooth off still ask first. A change of the planner and work inside a program wait for Enter or a click even
then, and so does a WhatsApp message.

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
| Only with the Pulse planner switched on, for a question about your plan or a change of it: what stands there for the next days, and your exams | Google, the same way |
| Only with work inside programs switched on: the text of the window it works in, while it works | Google, the same way |
| Only with WhatsApp messages switched on: the message and the name, after your Enter | WhatsApp Web, in your browser |
| The sentences it says out loud, also the answers to what you typed; and the greeting with your first name, soon after it starts. A slow answer is asked for up to three times | the speech service of Microsoft Edge |
| The song or video you ask for, when it plays on YouTube | youtube.com |
| What you ask it to search for | the search engine, in your browser |
| The weather, for the town you choose | open-meteo.com |
| Calendar addresses, a GitHub name or a limits address, only if you type one in | those sites |
| The sound of your microphone | nowhere. It is turned into words on your laptop, and not kept |
| What the bar reads from Pulse | nowhere by itself. Said out loud it goes to the speech service above |
| Your photos for the slideshow, and the list of what did not work (**Settings**, **AI limits**) | nowhere |

Use only your own Google login, on your own laptop, and do not share it. That is Google's rule.

## Not tested yet

- With the real Gemini. That is what the check is for. Work inside programs too: with a played Gemini only.
- WhatsApp messages on the real page of WhatsApp, in any browser.
- The Pulse planner of the page above with this bar on the screen. The part of the bar that talks to Pulse (`ears/pulse.py`) was tried
  with the public Pulse and a made-up plan: read, add, tick, delete, the times of prayer, and prayers hidden all worked.
- On other laptops than the one it was built on.
- The update from 1.0 and from 1.1 was tried in made-up folders with everything that can go wrong in them, not on a second laptop.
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
