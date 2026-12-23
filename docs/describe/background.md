# Background: Mikuda works while your hands stay free

**[new, phase 11e]** Mikuda works on web pages in its own Chrome window. The user plays, writes or reads somewhere else. The rules are in [safety.md](safety.md), section 12e.

## 1. In one minute

- The user presses **Background** beside the message box. It stays on until they choose another way, also after a restart. Off at first.
- Mikuda's own Chrome window opens behind the user's work. It is in the user's own Chrome, so sites they are signed in to work, with **no new sign-in**.
- The real mouse, keyboard and clipboard are never used, and the user's other tabs are never read.
- The bar always says the site, the step and Stop.
- Only Chrome, and only web pages. Desktop apps and Edge are not built.

## 2. The three parts

| Part | Where | What it does |
|---|---|---|
| The add-on | `addon/`, two files | Works in Mikuda's window through Chrome's own debugging tools. Knows a short list of actions and nothing else |
| The helper | `mikuda.exe`, started by Chrome | Passes messages between the add-on and the open Mikuda. Chrome lets only our add-on start it, by its fixed id |
| The line | `src/web/` | The helper comes in by the door with its own secret. That secret opens nothing else |

- The actions: begin, open, see, exact (a picture for Confirm), at and focus (what is there), hover, click, type, key, scroll, history, reload, end.
- Every message has the number of the work. After a stop, the guard sends nothing more, and the add-on refuses the old number.
- The add-on looks for Mikuda when Chrome starts and twice a minute after that. If it is not there, Mikuda starts Chrome without a window and waits up to 40 s.
- **[new, 2026-12-23]** The add-on can hold four works side by side, each in a window of its own, for helpers ([safety.md](safety.md), 12p). Closing one window ends only that work.
- When Mikuda is newer, it writes the new files at its start and tells the add-on once to read them again.

## 3. Setting it up, once

Chrome lets only the user add an add-on. Until it is in the Chrome Web Store, it is added by hand: Settings > Background > Show the folder, then `chrome://extensions`, Developer mode, Load unpacked, "Mikuda for Chrome".

Pressing Background writes the add-on's files and one line in the user's part of the registry, so Chrome knows the helper. Nothing is written before that.

## 4. One step

1. Read the page: a picture, and a list of names and places.
2. Find the thing by its name, or by the place the brain gave.
3. Ask the page what is really there: its names, its kind, whether it is a field, and for what.
4. Refuse: no name, another name, a frame, a file picker, a link to another program, a password, code or card field.
5. A risky name, or Enter in mail and chat: Confirm.
6. The add-on reads the same things **once more, just before**. Anything different: "the page changed", and nothing is done.
7. Do it, wait for the page to load, and read it again.

If no answer comes, or one that does not say whether it was done, the work ends. The step is never done again.

**Confirm** waits 30 s, as the user may be busy. Mikuda says aloud "I need your OK". The address, the names and every pixel around must be the same after the click. With no answer, the page stays open, and "go on" asks again.

## 5. What pages cannot do

Mikuda's window must never get in the user's way, so in it:

- New tabs and windows open in the same tab.
- Messages do not pop up. Mikuda reads them instead, and a yes-or-no question is answered **no**.
- Files are not downloaded, and file pickers do not open.
- The page cannot write to the clipboard or print.

## 6. Ways in and out

| The user | What happens |
|---|---|
| Presses Background, or chooses it in the first setup or Ctrl+K | It is on for every request |
| Says "background mode" | The same, but only from Do it, and only once the add-on was set up. From Show only, Guide and Answer only it needs a click |
| Says "in the background, find …" in Do it | Only this one task |
| Says "go on" after a cut-off Background task | It goes on in Background, never on the user's screen |
| Says "use my mouse" | Needs a click on Do it |
| Brings Mikuda's window to the front, or opens another tab in it | Pause: it is theirs |
| Stop, Esc twice, "stop", closing the window, Cancel on Chrome's bar | The end |

## 7. Learned by trying

| What happened | What we do now |
|---|---|
| Clicking in a covered window by Windows messages took the front | Not used |
| The same add-on in Edge took the front by itself | Chrome only |
| A browser of Mikuda's own needed new sign-ins, which looks like stealing a password | The user's own Chrome, with an add-on |
| A page's message box took the front | Messages are replaced before the page starts |
| The fields came back in another order, so every click was "changed" | Compared without the order |
| A click on a slow link came back before the next page had started | Wait from the click until the page comes |
| Chrome's "started debugging" bar slides in after about 0.3 s and moves the page | Wait for it once, and look again for a thing that moved |

## 8. Known limits

- Chrome warns that the add-on can read and change websites, and shows its "started debugging" bar while Mikuda works.
- Things in frames are refused. Many payment forms, some sign-in boxes and some editors are frames.
- Things with no name are refused. Pages that never stand still fail the check after Confirm.
- Sign-in pop-ups may not work, as they open in the same tab.
- One Chrome profile at a time: the first whose add-on comes in.
- A game in real full screen hides the bar. Use a borderless window. Esc twice in a game also stops Mikuda. Some anti-cheat programs may not like a program that watches the keyboard.

## 9. How to test

- `cargo test`: a pretend add-on with a pretend page (`src/web/pretend.rs`). No Chrome, window or network.
- `mikuda try background`: a real try with no brain. It opens example.com, follows its link and goes back.
- Live tests 90 to 99.
