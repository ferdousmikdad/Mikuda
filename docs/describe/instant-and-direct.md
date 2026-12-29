# Instant commands, direct actions and timers

Phase N6. No model is needed. Finished code: `moved/src/instant_words.rs`, `file_requests.rs`, `actions.rs`, `actions/bin.rs`, `timers.rs`, `open_windows.rs`.

## 1. Why

The fastest way is not asking a model. These took about 0.4 to 1.3 s in all. They still pass **every** rule in [safety.md](safety.md): "press delete" waits for a click, like anything else.

## 2. Instant commands

Only whole, clear sentences. Anything else goes to the brain.

| Kind | Examples |
|---|---|
| Scroll | "scroll down": 5 steps, at the middle of the front window |
| Everyday (`src/instant/everyday.rs`) | "what time is it", "what day is it", "how is the battery", "what is 15 percent of 2400" (two numbers only), "hello", "what can you do". Answered on this computer. A battery or clock that cannot be read goes to the brain |
| Sound and song | "volume up", "set the volume to 50", "mute", "pause the music", "next song". Only for the user's own words, never as a tool of a brain. "Pause" never starts a song. A video in a browser goes to the brain, as its buttons cannot be pressed from outside |
| Not said when | "remind me to pay the rent" asks when; "set a timer" asks how long; "remind me on Friday to …" goes on Friday's list |
| Repeat | "scroll down every 20 seconds", "press down every 15 to 20 seconds": only scrolling and moving keys, with no brain; each round checks the same app is in front. Hand pauses, "continue" goes on, Esc twice stops. See safety.md section 9 |
| Shortcuts | copy, paste, undo, save, new tab, close tab, go back, zoom in, show desktop |
| Keys | "press ctrl+shift+f5" |
| Type | "type hello". Only if it is clearly the text itself, not "type my address" |
| Open | An installed app, a known site, or an address like wikipedia.org |
| Windows | switch to, minimize, maximize, close, quit, "what is open?" |
| Screens | "next screen", "previous screen", "go back to my screen" (see below) |
| Search | "search for logo design", "search cats on youtube" |

- **"Open X" switches to X if it is already open.**
- **Other screens [new, 2026-12-23, asked for by the user]:** a full-screen app or another desktop is a screen of its own. "Go to Orca" goes there; "next screen" and "previous screen" press the system's own keys (Mac: Control and an arrow, Windows: Win, Ctrl and an arrow), then look whether the screen changed, and say so if not.
- **Mikuda stays where the task ended and waits.** It goes back only when told: "go back to my screen" after it, or "... and come back to this screen" at the end of the request. "My screen" is the last place the user went to themself, not a place between two tasks. A task that was stopped, failed or taken over does not go back. "Go back" alone is still the browser's page before.
- Misheard names are matched (1 or 2 letters, only if one app fits) **only to open**. Never to close or quit: a wrong guess could lose work.
- Polite words are ignored. So is "I told you, ..." or "I said ...". "I need calculator" opens it, only with an exact name. "F-I-G-M-A" is put together again.
- **"Open calculator and type 2":** the app opens at once, only with an exact name and never a website, and the brain does the rest with its window in front.
- The answer does not wait for a picture nobody reads.
- The apps come from the Start menu list, read in the background at the start.
- Only the **end** of a window title names the program. A web page about Figma is not Figma. Edge puts invisible letters in its titles; remove them.
- **Bangla with English letters** ("kota baje", "chrome kholo", "awaj komao") is read the same way.
- **Bangla:** a clear Bangla command ("ক্রোম খোলো", "নিচে স্ক্রল করো", "৫ মিনিটের টাইমার দাও") is turned into the English one first (`src/instant/bangla.rs`), so the same checks apply. Anything not clear goes to the brain as it was said. The answer comes back in Bangla.
- Asked from Mikuda's own app window: go back to the window before it first (Alt+Tab, wait 200 ms), or the keys land in the chat box. With no window to go back to, as on the Desktop, looking, opening and switching go on; keys and clicks are refused, and the brain never gets the things in Mikuda's own window.

## 3. Files and pictures

They use what is selected in File Explorer or on the Desktop, and count **only while one of them is in front**. "Delete this" anywhere else goes to the brain.

| Action | Details |
|---|---|
| Zip, unzip | Unzips into a new folder. Refuses a zip that would write outside it |
| Rename | Keeps the ending. Several files get numbers |
| Move, copy | To Desktop, Documents, Downloads, Pictures, Music, Videos |
| Delete | Recycle Bin only |
| Open, show | 5 at most |
| Compress pictures | JPEG quality 75, longest side 2560, named "-compressed". Thrown away if not smaller. Other files are zipped instead |
| Convert | PNG or JPG, quality 92 |
| Make a PDF | One picture a page, quality 90 |
| Undo | The last action, for 10 minutes |

**Rules:**
- **Nothing is ever overwritten.** A taken name gets " 2".
- Nothing is ever deleted for good. On a drive with no Recycle Bin, Windows warns first.
- Asks first: every delete, and moving or renaming more than 10.
- **A model cannot invent a file action.** Mikuda makes a plan, keeps it, and gives it a secret number. Only that plan runs, and only once.
- File names are never put into a command. They are passed beside it.
- The user's folders may be inside OneDrive. Ask Windows where they are.
- If several Explorer tabs have files selected, ask the user to keep one.
- Photos are turned the right way up, and see-through parts become white in a JPG.
- PNG, JPG, WebP, GIF and BMP. An animated GIF keeps one picture. Not TIFF or HEIC.

**Known weak spots:** the list of what to undo is lost when Mikuda closes. If moving several files fails in the middle, the ones already moved stay moved and cannot be undone by voice. **[new]** Keep the undo for the part that was done.

## 4. Timers and reminders

- "Set a timer for 10 minutes", "remind me at 5 pm to call mom", "how much time is left", "cancel the timer".
- **[2026-12-29]** Also "remind me at 8 pm that I need to …", "… about …", "tonight at 8", "set a reminder for …" and "show my reminders". Any other sentence goes to the brain, which keeps it with the `remind` tool. Mikuda never uses the computer's own reminder app, unless the user names it.
- A reminder is said like a person: "Hey, you told me to remind you: call mom."
- A time with no am or pm means the next one to come. "Tomorrow at 9" is in the morning.
- Saved, so a restart does not lose them. One that ended while Mikuda was closed is told at the next start.
- They ring only while Mikuda runs. At the end it says the message and beeps, in case speaking is off.
- **[new]** If the PC slept, check the calendar time after waking. The old version counted with a running clock and this was never tried.

## 5. How to test

- The finished code brings its own tests.
- With the pretend desktop: keys leave our own window first, and "press delete" asks.
- By hand, typed **and** by voice, on test files: every row of both tables. In the old version moving, copying, quitting and a confirmed delete were never tried live, and nothing here was tried by voice.

## Phase F13: open what is on the screen

"Open / click / play / select / choose / tap / watch / go to / show" and a name: Mikuda reads the window in front and clicks the one link, button, menu item, tab or list item whose name clearly has all the words. Never plain text, fields or check boxes. Several or none: the brain does it. Risky names still need Confirm. About 1 second, no model.
