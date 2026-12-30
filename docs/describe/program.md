# The program: starting, the app window, settings and health check

Phases N1 (start) and N6 (the rest).

## 1. Commands

| Command | What it does |
|---|---|
| `mikuda app` | Opens Mikuda. With `--toggle` it closes one that is running |
| `mikuda mcp` | The tool server. `--print-config` prints the settings for Claude Code or Codex and does nothing else |
| `mikuda doctor` | The health check. `--json` for programs |
| `mikuda do "…"` | One request from the terminal, for testing |
| `mikuda voice-server` | Hidden. The voice in its own process |

Errors go to standard error, in one plain sentence. `run.bat` opens and closes Mikuda with no terminal window.

## 2. One at a time

Two Mikudas would fight over the mouse. A second start either says "Mikuda is running already" or closes the first, through a named signal in Windows (`moved/src/single.rs`).

## 3. The app window (N6)

- Chat, brain picker, voice switches, Stop, Resume, and a live picture of the screen that can be hidden. Look: [look.md](look.md).
- In N6 it may open in Microsoft Edge without an address bar, on the second monitor if there is one.
- **Phase 8, Windows:** Mikuda's own window with WebView2, a tray icon and a quick panel. Closing it hides it; Quit in the tray or the page closes Mikuda. Without `WebView2Loader.dll` beside the program, or without the WebView2 runtime, it is Edge as in N6.
- **Phase 9, settings by words:** said or typed, the same rule. Words may only make Mikuda safer or more private: private mode on, spoken replies on or off, wake word off, the voice, the look, start with Windows, show only, answer only, the local brain, and Voice ID on once the voice is learned (11d). Voice ID off, learning or deleting the voice, private mode off, a cloud brain, "use my mouse", wake word on and a new talk key need a click: nothing changes, and the window opens the place to click. Only whole, clear sentences count; the rest goes on as a request.
- **Settings by voice, wider (asked for by the user on 2026-12-25):** each mode is found in the user's own words ("make yourself in the notch", "bangla mode on", also in Bangla), and words Whisper often writes wrong are put right, only when the whole sentence is then a setting (`src/setting_words.rs`). New by words: Bangla or English, the speech model when it is already here, the microphone, morning plan, evening report, Watch mode, the small brain's notes, the notch's screen, new versions, the name for the user, opening a part of Settings, "what can I change" and "what mode are you in". Still a click: everything in the line above that was one, getting a model, Sarvam, and earlier requests for the AI.
- **Writing mode:** [safety.md](safety.md) 12w. Code: `src/writing.rs`, `src/brain/writing.rs`.
- **Starting Mikuda again** while it runs shows the window that is there. There is only ever one.
- **The installer** (`installer/`) puts Mikuda in `%LOCALAPPDATA%\Programs\Mikuda` for this user only. Uninstalling keeps settings, history and voice files unless the user says Yes to deleting them.
- Show the state, each request, each reply, what it is doing, and how long it took. Keep the last 200 lines.
- **It cannot say yes to a risky action.** It says "Look at Mikuda to confirm".
- Use our own colours, **not the orange of the old page**.

**The page is served only to itself:**
- A random port that only this PC can reach.
- A new secret with every start. Every request must carry it.
- Check that the request was made to our own address. This stops a website from reaching us by a trick with names.
- Requests over 16 KB are refused. The browser keeps no copy, and no other page may show ours inside it.
- The picker accepts only what it offered itself.

**Closing:** when the window has been silent for 120 s, Mikuda closes. Browsers slow down hidden windows, so the time must be generous.

## 4. Stop and start again

After Stop, a new session starts by itself, ready for the next request. The old version also loaded the local model again, which takes long. **[new]** Keep the model server running and only drop the conversation.

## 5. Files

Everything is in `%LOCALAPPDATA%\Mikuda` (`~/Library/Application Support/Mikuda` on Mac, `~/.local/share/mikuda` on Linux).

| File | What is in it |
|---|---|
| `settings.toml` **[new]** | Brain, models folder, wake word, talk key, voice, place of the character, theme; from phase 9 also private mode, the way of working, whether the user agreed to what is sent, and whether the first setup is done; from phase 10 the picture size measured for the Claude API and the local model (`picture_claude`, `picture_local`); from phase 11d whether only the user's voice is answered (`only_my_voice`); from phase 11e whether the Chrome add-on was asked for (`add_on`). **Never keys:** those go to Windows Credential Manager, as `Mikuda/claude-api-key` and `Mikuda/gemini-api-key` |
| `Mikuda for Chrome`, `chrome-helper.json`, `add-on-door.txt` | Phase 11e, only once Background was chosen: the add-on's files, what Chrome starts as its helper, and the helper's own way in |
| `timers.txt` | Timers and reminders |
| `task-times.csv` | Times of each request. It holds the text of every request, so say that in settings. From phase 10 also the picture size and how long the list of things took; from phase 57 the model and the tokens the service had kept; a file from before these columns is kept beside as `task-times-before-….csv` |
| `dashboard.json`, `ai-left.json` | Phases 55 and 57: the cards with what was read last, and what is left of a limit |
| `hand-times.csv` | The user's own times by hand for the test tasks, for `mikuda times`. Made empty by that command the first time |
| `whisper`, `voice`, `llama.cpp`, `models` | Speech and model programs, and local models, downloaded: [dependencies.md](dependencies.md) |

- If a settings file is broken, use the defaults and say so. Never crash.
- Write to a new file first and then swap, so a crash cannot leave half a file.
- Environment settings start with `MIKUDA_` and win over the file.

## 6. Health check

Says for each part: fine, or missing and how to fix it. Monitors and scaling, picture, mouse and keyboard, watching the user, microphone, speakers, Whisper, Kokoro, llama.cpp, models found, Claude Code and its sign-in, keys (only there or not there).

It never sends anything, never shows a key, and never moves the mouse. Each check has a limit of 3 s.

## 7. Size

The old program was 34.7 MB, with an aim of 16 MB. Write down the size at each phase and what each new library adds.

## 8. How to test

- Each command starts and ends cleanly, also with a wrong word.
- Requests with no secret, a wrong secret or a wrong address are refused.
- Broken and missing settings files.
- By hand: open and close with `run.bat`, and twice quickly.
