# The look

Our own design: the Mikuda character with its blue cloud, plus the user's Homeport style. Follow it from the first screen. Pictures to keep open: `moved/assets/mikuda-character.png` (shape of head, ears, bar, stop button, X) and `moved/assets/mikuda.png` (the newest character, with the cloud).

**Decided by the user:** the character and cloud stay exactly as they are. No icon follows the user's pointer. Cursor, quick panel and setup screens are our own new drawings.

**Never use:** an orange drop, orange as the main colour, or a blue-to-orange sky picture. Those belong to others.

## 1. The character

- A cloud of six round lobes, blue, with a soft light edge, some violet below, and a shadow under it.
- On it a cream head, a rounded square that is nearly a circle, with one upright, rounded ear on each side, not touching the head.
- Two dark, upright, rounded eyes with a small light in each. No mouth.
- Light comes from the top left. Blue light comes back from below.

| Part | Colour (red, green, blue) |
|---|---|
| Head in the bar's buttons and dots | 238, 240, 226 |
| Eyes | 16, 26, 40 |
| Light in the eye | 150, 178, 214 |

**Cloud colour by mood:** blue normally · amber 255, 176, 32 for paused and asking · red 255, 84, 112 for an error · green 46, 208, 130 for done · grey 140, 148, 162 for stopped. What is white stays white.

**Eyes by mood:** idle, listening, typing: tall · working: a little shorter · thinking: looking up · asking: wide · paused, stopped: half closed · error: sad slanted lines · done: happy arches · blink: a thin line.

**Program icon:** the same drawing at 16, 24, 32, 48, 64, 128 and 256 pixels. Under 48, the eyes are 1.25 times bigger.

## 2. Sizes of the character and bar

In points, multiplied by the display scaling.

| Part | Size |
|---|---|
| Room for the character | 124 × 116 |
| Cloud in it | 108 × 108, at 8, 4 |
| Bar | Starts 102 below the top, tucked under the cloud. Corners 22 |
| Bar width × height | **Always one row, 44 high.** As wide as its words, at most 370 (a message 560, a question on the bar 640); longer words end in "…", and the whole answer is in the app's chat. In the middle under the character; near a screen edge it slides inside. While the mouse is over the bar its right end stays where it is, so Stop never slips away from the hand |
| Small box | Black pill 34 high, round ends, a thin light edge (white, about 35%) and a soft shadow. Words 14, half bold, white. A question has a white ring of 14 in front that runs down with the time: "Tab to send", "Click here to delete". A message has no ring: "What comes after Design?". At most 420 wide |
| Stop button | Round, 32. Dark circle, cream rounded square of 12 |
| Resume, Cancel | 78 × 32, corners 14 |
| Confirm | 92 × 32, corners 14 |
| X | A 24 circle in a 28 space, top left |
| First place | 210 from the right and 260 from the bottom of the free screen area |

## 3. The bar

- Dark glass: 46, 47, 50 and 95% solid, with a thin light edge: 190, 192, 196 and about 43% solid, 1.25 wide. A real blur is harder and can come later.
- No dot: the cloud shows the mood. The words start 18 from the left. A question on the bar has an amber ring in front.
- Words 14, half bold. Small words 13.
- **New text colours**, as the old ones were not ours: main 247, 248, 242 · quiet 165, 170, 180.
- Confirm and Resume are cream with dark words. Cancel is dark with light words.
- Three jumping dots after "Thinking", one after another, one round in 1.1 s.

## 4. Our cursor

- A small rounded arrow in the cloud's blue with a thin white edge and a soft shadow. Not a drop.
- **As small as the system's own cursor,** about 17 points, and **behind the user's own:** 5 points to the right and down (asked for by the user on 2026-12-30; it was about 24 before).
- It must read well on white, black and busy screens.

| State | What it shows |
|---|---|
| Working | Glides to the target. A short, fading blue trail. A small ring spreads out at each click |
| Thinking | Waits where it is, with a slow soft glow |
| Asking | Waits beside the target. A thin amber outline around what will be clicked, and the small box with the question just above it, never on it |
| Paused | Amber, still, with a pause sign |
| Error | Red, shakes once |
| Done | Green, a check mark, then fades out |
| Show only, Guide (phase 11a) | Waits at the corner of the thing it means, with a slow soft glow and a thin **blue** outline around it; amber when that step is risky. The user's own pointer is never moved |
| Idle, listening | **Not shown.** The character shows these |

The face, bar and cursor always show the same state.

## 5. Style of all windows

- Like Homeport: light and dark following Windows, neutral black and white, rounded cards, pill-shaped switches, plenty of space.
- One strong colour only: the cloud's blue, about 14, 120, 255, for the main button, links and the chosen item. Amber, red and green only for states.

| | Light | Dark |
|---|---|---|
| Background | 246, 247, 249 | 14, 15, 18 |
| Card | White | 24, 26, 30 |
| Lines | 226, 229, 234 | 42, 45, 52 |
| Words | 18, 20, 24 | 236, 238, 242 |
| Quiet words | 100, 106, 116 | 148, 154, 164 |

These are a starting point, not taken from Homeport's files. Compare with Homeport before phase 8.

- Segoe UI on Windows, the system's own font elsewhere. Words 14, titles 20 and bold. Cards have corners of 14, buttons 10.
- Words must be readable: check contrast in both themes. Everything works with the keyboard, and never show a state by colour alone.
- Motion is short (150 to 250 ms) and off if Windows is set to show no animations.

## 6. App window

**N6, simple:** top row with the small character, its state, brain picker, Resume and Stop. Below it the chat, and beside it the live screen, which can be hidden. At the bottom a text box, microphone and Send. Voice switches in a small row.

**Phase 8, full:**

| Part | What is in it |
|---|---|
| Left side | Home, Tasks, History, Routines, Settings, with counts |
| Bottom of the left side | Mikuda's face and state, light or dark, quit |
| Top | Search, Ctrl+K for commands, New task |
| Home | Tasks done today, the brain in use, live screen |
| Right side | Chat, brain picker, "do it" or "answer only" |
| Drawer | Everything that happened in one task |
| Settings | Voice, brain, privacy, talk key, how it works, start with Windows |

"Time saved" only when it can be measured honestly.

**Phase 9, new look (chosen by the user on 2026-12-18):** like a team chat app, so separate agents can be added later. Only the layout and feel come from the user's picture; every drawing and line of code is our own.

| Part | What is in it |
|---|---|
| Thin bar on the left | Mikuda's logo; Chats, History, Saved steps, Screen with counts; at the bottom How it works, Settings and Mikuda's face with a state light |
| List beside it | Search and New task. Chats: a folder "Agents" that folds, with Mikuda as the one agent (brain as a tag, last line, time). The other places show their list here |
| Main card, rounded | Top: face, name, state, what it does, brain picker, Resume, Stop. Chat: a time line, your words on the right, Mikuda's on the left with its face and blue name, notes in the middle. At the bottom one round box with "Do it / Answer only", the text, microphone and send. A task from History, or the live screen, shows here instead of the chat |
| Settings | A sheet over the window, soft glass like the system's own: sections on the left (General, Voice, Brain, Privacy, How it works), the section on the right. Ctrl+, opens it, Esc closes it |
| Memory and Undo **[phase 11b]** | Settings > Privacy lists the memory, one fact per line with Forget on each, then "Show the file" and "Clear all" (a second click to be sure). A History task that changed files has Undo beside "Ask again"; an undone one says so; one with clicks or typing says they can't be undone |

- **A job [phase 11c]** shows as "Job" in the Agents folder, and as a line above the chat: the folder, the work, what it does now, how many changes, its time and "Stop job". When it ends: its answer, "Recycle … it suggests" if it noted any, and Hide. While nothing else runs, the bar under the character says "1 job running", with Stop.
- **The window's own buttons follow the system:** on Windows the usual minimise, maximise and close on the right; on Mac the three coloured dots on the left. The rest looks the same on both.
- Later, each agent gets its own face, colour and chat in the list. Folders the user makes come with them.

**New look (chosen by the user on 2026-12-19, replaces the one of phase 9):** a clean assistant window, from the user's picture. The layout is from the picture; words, drawings and code are our own.

| Part | What is in it |
|---|---|
| Thin bar on the left, 72 | Plain icons, the chosen one on soft grey: Agents, Chat, History, Saved steps, Screen (with counts), Skills, Background in Chrome. At the bottom How it works, Settings, and Mikuda's face with a state light |
| List beside it, 264 | The place's name and a search button. Agents: a folder that folds, with Mikuda, and a designer for each design skill that is on (heads only, without the flower). Chat: this chat, a job if there is one, three saved steps. History: the tasks under Today, Yesterday and Earlier, which fold. History and Saved steps have a filter |
| Top | Face, name, state, "Search everything" with its keys, Resume only when paused, Stop |
| Home, on a soft grey panel | Shows until something is said, and after "New task". Mikuda's face and a greeting; three cards with small words: a dark card with the brain and what the chosen way does; the last three tasks, or three to try; a suggested request; four pills of the same width: Connect Chrome, Demo Task, Browse Skills, Memory. A suggestion, a saved step or "Ask again" only fills the message box: the user sends it |
| Message box | The five ways on top, the text, then "+" for a new task, the brain picker, Voice (hold) and Send. Below it one line: it can make mistakes, Esc twice stops it, Your Privacy |
| Ctrl+K, or Command+K | Search in tasks, saved steps and commands, or ask Mikuda. The same keys or Esc close it |

The dark look (chosen by the user on 2026-12-19, from their picture, then made lighter, with a step between the columns) replaces the dark column of section 5 for this window and the quick panel. Plain greys with no blue in them; a card or a button stands out by its grey, not by a line. The light look is unchanged.

| Dark | Colour |
|---|---|
| Thin bar, with a line beside it | 16, 16, 18 |
| List and top row | 24, 24, 26 |
| Main panel | 32, 32, 35 |
| Cards, message box | 42, 42, 45 |
| Buttons | 56, 56, 60 |
| The chosen icon | 44, 44, 47 |
| The user's own words | 60, 60, 64 |
| Lines, where one is still needed | 50, 50, 53 |
| Words | 247, 244, 239 |
| Quiet words | 163, 163, 163 |

More agents will come in the Agents place.

**Black, white and grey (phase 44, asked for by the user on 2026-12-29).** This replaces the colours above and the "one strong colour" of section 5 for the window. The dark look is the first one; light and "as the computer" stay as choices.

| Part | Dark | Light |
|---|---|---|
| Thin bar | 12, 12, 12 | 247, 247, 247 |
| List and top row | 20, 20, 20 | 255, 255, 255 |
| Main panel | 26, 26, 26 | 248, 248, 248 |
| Cards | 33, 33, 33 | 255, 255, 255 |
| Main button, switch that is on, counts | 240, 240, 240 | 18, 18, 18 |
| Lines | 44, 44, 44 | 229, 229, 229 |

- **Blue belongs to Mikuda:** its cloud, and a small sign for work that runs now. Never a button.
- **The thin bar** shows the places the user pinned. The three dots open all places, each with a pin.
- **Settings** has a search field, and its pages in four groups: Mikuda, Your work, You, More.

## 7. Quick panel (phase 8)

A small card that opens from the character or the tray icon, about 380 wide. From the top:

1. The small character, the state in words, a settings button.
2. A text box with a microphone, and the talk key written beside it.
3. The way of working as a switch with three parts: show only, background, use my mouse. One plain sentence below says what the chosen one does.
4. **Now:** the task in the user's words, a running time, and Stop.
5. The steps. Done ones have a check and their time. The current one is bold with a moving ring. Later ones are quiet.

**Show only steps Mikuda really knows.** Never invent coming steps. Write steps in plain words: "Clicked the search box", not "click 0.4 0.2".

## 8. First setup (phase 9, made new in phases 28 and 45)

It fills Mikuda's window. **Left:** a night in black and grey, with hills, a field and a small house, and Mikuda on its cloud. With each step it becomes morning. When Mikuda knows the user's name it says it: three dots that grow, and then a bubble with the name. **Right:** a talk, one question at a time: the last question, the user's answer, a word back, and then the new question. On top Back, five dots (one for each part) and "Skip setup". Continue is always in view. In a narrow window the picture is a strip on top.

**Mikuda says the sentence out loud**, and it is always written too. Code: `src/window/guide.rs`, `guide.js`, `guide.css` and `plan.rs`; the page puts them in.

| Part | Screen | What happens |
|---|---|---|
| You | Hello | English or বাংলা |
| | Name | Written; it shows in the bubble while it is written |
| | Work | What takes too much time: seven things, or own words |
| | One job | A job that comes back, with ideas that fit the last answer. It goes to My jobs |
| Mikuda | Ears and voice | Download, with bars, MB of MB, and the time left. It goes on while the user goes on |
| | Access | One permission at a time, with why. Words and an arrow stand beside the system's settings window. At the end Mikuda starts again once and comes back here |
| Brain | Brain | Claude, ChatGPT, Gemini, a free one on this computer, or more. One button: Download, then Connect, then Continue |
| | What is sent | Only for a cloud brain, and then it **cannot be skipped** |
| Try it | Microphone | Bars that move with the voice. Only the loudness is measured; no sound is kept |
| | Talk | Hold the talk key and say hello, or a name if none was written |
| | Ask | "What time is it?", with no AI |
| | Hands | The pointer goes down a small list; the user's own mouse stops it. **This is the control test** (`safety.md`) |
| Ready | Phone | The user's own cloud, now or later |
| | Ready | What Mikuda will remember, and three first tasks to click |

- **The answers** about the user are only a note until the last screen is ended with a real click (`safety.md` 12x). Then the name is kept, the work goes to the memory, and the job to My jobs. Mikuda never starts that job alone.
- **Why this order:** before the permissions Mikuda cannot see a real click, so an AI cannot be connected yet. Talking waits for the voice, which comes meanwhile.
- **Left out:** what is here already. Talk and Ask wait until the voice is here.
- **Going on:** closed or started again in the middle, it opens at the same screen (`setup_step`), and the voice download goes on where it was, also when the setup is done.
- **Without the voice:** the last screen says "I cannot hear or speak yet", with Download beside it, and the button is "Finish without my voice". The chat says it once more. In Settings, Voice, a locked switch says why and has its own Download.
- **Double clicks:** Stop, which stands where Download was, waits 1.5 s, and the guide's big button half a second after its words change.
- **Try as a new user** (Settings, General): the same screens with pretend downloads, permissions and sign-ins. It changes no setting, and the practice list counts for nothing. The microphone, the talking and the pointer are real.
- Private mode and the ways of working are in Settings. The usual way is "Use my mouse".

**The guide's voice:** 23 short sentences, in `LINES` in `guide.rs`. In English they are recorded with Mikuda's own voice (Kokoro, Apache 2.0) and come with the program (about 390 KB), as it must speak before any download. In Bangla a Mac's own voice says them, live; its recordings may not be given away. Without such a voice they are only written. After a change of a sentence:

```
MIKUDA_GUIDE=/tmp/guide MIKUDA_PROGRAM=target/debug/mikuda cargo test the_guides_voice_is_recorded -- --ignored
ffmpeg -channel_layout mono -i X.wav -af "loudnorm=I=-18:TP=-2,aformat=channel_layouts=mono" -ar 48000 -c:a libopus -b:a 32k -application voip assets/guide/X.ogg
```

The wake word sleeps while the setup is open, as the guide says "Mikuda" itself.

**Show only (small part, phase 9):** instant commands that act say they did not; a brain gets no hands and is asked to say, in a few numbered steps, what it would do. It is also the third choice beside the message box.

**Show only and Guide (phase 11a):** beside the message box are now Do it, Show only, Guide and Answer only, and the same four are in Ctrl+K. Background joined them in phase 11e. Show only and Guide point on the screen (section 4); see `plans/features.md` section 5.

**Background (phase 11e):** a fifth way, between Guide and Answer only, also in Ctrl+K. Settings has a part "Background" with whether the add-on is connected, the steps to add it, and why Chrome warns. In the quick panel the five ways have their own row above the message. While it works, the bar says "site · step", and our cursor is not shown, as there is nothing of it on the user's screen.

## 9. How to test

- **Pictures without touching the screen:** `MIKUDA_EDGE=<Chrome> MIKUDA_PICTURES=<folder> cargo test pictures_of_the_setup -- --ignored`, also with `MIKUDA_STEPS`, `MIKUDA_THEME`, `MIKUDA_LANGUAGE` and `MIKUDA_SIZE`. `pictures_of_the_page` does the window. `a_page_to_click` gives a page with a pretend computer behind it.

- Draw every mood, screen and theme to a picture and show the user. A look is only done when the user has seen it.
- Check at 100%, 150% and 200%, in light and dark, and on a white and a black background.

## 10. The notch at the right edge (phase 49)

- **Always there, and small:** a black shape 54 wide that grows out of the edge with a soft curve above and below, in the middle of its height. In it only faces: Mikuda, up to 6 helpers in their own colours, how many wait for the user (amber), and a plus for a new helper. More helpers are behind "+3".
- **Points on a face:** blue works now, amber left something for the user. The faces keep their order; who works or waits is always among them.
- **Mouse on a face:** it grows a little, and its name stands beside it.
- **Click on a face:** its chat comes out: a small dot, a bigger one, then the bubble, a little too big for a moment, as the name in the setup. 320 wide, in 0.42 s, and back in 0.16 s. A second click, ✕ or Esc closes it. So does 10 s without the mouse, unless this one works or the user writes.
- **In the bubble:** who it is and what it does, Stop for only this one while it works, an arrow to the same chat in the window, the last lines, and a box to write in. The keyboard is taken only after a click in the box. What is written in a helper's chat goes to that helper.
- **Clicks:** only a real hand presses here. Beside the black, clicks go to what is under it, and so do Mikuda's own.
- **Hidden** while an app fills the screen when "Hide in full screen" is on, or switched off in Settings, General. As all of Mikuda's pieces it is not in the pictures the AI gets.
- Without animations in the system all of it comes at once.
- Code: `src/ui/side.rs`, drawn in `src/ui/draw.rs`; who works is in `src/life/crew.rs`. `mikuda pictures <folder>` draws `mikuda-side.png`.

## 11. Calendar, Files made and Usage (phase 51; Usage grew in phase 57, section 13)

Three places of the bar on the left, at first only in its menu "All places"; who uses one pins it.

- **Calendar:** a month, from two months ago to about three ahead. On each day what Mikuda does by itself, the user's own jobs, reminders and tasks; a click on a day lists it whole below. It only shows: changes are in the Planner, or said.
- **Files made:** the files of the last 200 tasks that Mikuda made or changed and that are still there, with kinds and a search. The page gets the name of a file and of its folder, never the whole path. "Show in folder" needs a real press, and never opens the file, so nothing can start from here.
- **Usage:** requests, how many needed no AI, AI answers and tokens, for 7 days, 30 days or all; a bar for each day and a table by what answered. All added up from task-times.csv and its older files, by the user's own day. The words of the requests do not go to the page.
- **Colours:** grey bars. Blue stays for work that runs now.
- Code: `src/window/look.rs` and `look.js`.

## 12. Clean home, tabs, Planner and Workflows (phase 54, asked for by the user on 2026-12-30)

This replaces the home and the settings sheet of section 6.

- **Home:** the face, a greeting, the message box and one suggestion. Nothing else. The five ways of working are in a small menu in the message box.
- **Every place is a tab** that fills the window: Settings and its pages, the Planner, Workflows, History, Calendar, Files made, Usage. No sheet over the window. The chat is only in Chat and Agents.
- **Planner:** a greeting, New project and New task. Four views:
  - *Overview:* what waits for the user, four numbers with a ring, tasks, deadlines, progress of the projects, and who does what.
  - *Board:* To do, Doing, To check, Done. A card is carried with the mouse, or changed in its form.
  - *List:* all tasks by day.
  - *Every day:* daily jobs and My jobs.
- **A task** has a person (the user, Mikuda, a helper or a branch), a deadline, a project, a priority, notes, and what came out.
- **Workflows:** a card for each, and ideas to begin with. A step is Get, Think, Check or Do, each with who does it.
- **Colours:** a project has one of eight colours, only as a dot beside its name. Red is late or not done, green is done.
- Code: `src/window/planner.rs`, `planner.js`, `planner.css`, `flows.js`; `src/life/planner.rs`, `flows.rs`; `src/brain/plans.rs`.

## 13. Dashboard, Work and a fuller Usage (phases 55 to 57, asked for by the user on 2026-12-30)

- **The bar on the left** at first: Agents, Chat, Work, Dashboard, Planner, Workflows, Apps, Skills. History moved to "All places".
- **Work:** what needs the user, with the buttons right there; who works now, each with Stop; what comes next today and tomorrow; what was done today.
- **Dashboard:** small cards. *Ready ones* need no AI: Waiting for you, Upcoming deadlines, Done each day, What comes next, Open tasks, Project progress, AI used each day, Last runs of workflows. *Own ones* are a question, by voice or in the form, shown as a number, a chart, a list or a note, and read again by a click or at a time.
- **A card** has at most two buttons: read again, and "…" for change, wide, order and take off. An old reading stays when a new one fails, with why.
- **Usage:** also about what it cost, apart for the user's own keys and for a plan that is paid already; by day and by model; and what is left of a limit where the AI says it. A model with no known price shows "–", never 0.
- **Colours:** grey bars and lines. Red only for what did not work.
- The name of a place stands once, in the bar above, not again on the page.
- Code: `src/window/dash.rs`, `dash.js`, `work.rs`, `work.js`, `look.rs`, `look.js`; `src/life/dash.rs`; `src/brain/cards.rs`, `left.rs`, `prices.tsv`.

## 14. Point and ask (phases 58 to 60, asked for by the user on 2026-12-30)

- **Hold Option** alone for 0.35 s: our cursor shows behind the user's own. Moving the mouse draws a soft blue line, with no click. The user speaks while holding, then lets go.
- **What a mark means:** a circle is what is in it; a line under words is those words; resting on a thing is that thing; two or three marks, each within 8 s, are asked about together.
- **The answer** is in a small black bubble beside the mark, never on it, and by voice. It has Ask… and Copy, and an X. The bar is quiet meanwhile.
- **Nothing said:** the bubble has Explain, Translate, Copy text and Ask…. After resting for less than 1.2 s with nothing said, nothing shows.
- **More questions** ("why?", "make it shorter") are about the same mark until Esc, the X, a new mark, or some time with no use.
- **Said about a mark:** explain, translate, add up, compare, write a reply; copy this; make a task; remember this; put it on my dashboard; click this.
- Settings, General: Option, Control or Off.
- Code: `src/system/point_key.rs`, `src/life/marks.rs`, `src/ui/mark.rs`, `src/brain/mark.rs`.

## 15. One list, chats and devices (phase 70, drawn first and approved by the user on 2027-01-02)

This replaces the thin bar, the two lists and the chat's look of sections 6, 11, 12 and 13, and the phone's four tabs.

- **One list:** Mikuda on top, then helpers, branches, the Head of Design and the user's devices, the one who spoke last first. A row has a round picture, a name, the last words, the time, and a blue point for something new. A device has a green or grey point: on or off.
- **Colours:** black, white and grey. Each helper has the colour of its own face, also for its bubbles (section 16). The user's own words are grey in dark and black in light.
- **A chat:** who it is and what it does on top; the user's bubbles on the right, theirs on the left; a file as a card in the bubble; buttons in the bubble. The name above a bubble shows only where several speak.
- **On the computer** three parts: the list (250), the chat, and a device at the side (236). "Settings and more" at the bottom of the list holds all other pages; an arrow goes back to the chat. Plus: new helper, new branch, a phone or a computer. In the search field Enter opens the first; "Search everything" is below, and on Ctrl+K.
- **The device at the side** shows a drawn screen, Files, "Give it a job", the daily jobs (only of this computer), and the last files. The other computer is there from the start where there is room. Its real screen comes with phase 71.
- **The message line:** plus for a new task, the text, the microphone, send. Below it, small: the way of working and the brain.
- **A narrow window** shows the list or the chat, as a phone does.
- **On the phone** the list, with the four most used big on top, and "My day" as a row. Settings and plus are at the top. The microphone writes the words so they can be read first; the round button talks and sends at once. A computer has its own page with Files, See it and its jobs.
- Nothing is pinned any more: the setting `rail` is gone.
- Code: `src/window/list.js`, `list.css`; `phone/lib/list_page.dart`, `tones.dart`, `screens.dart`. Pictures of the phone's pages: `PICTURES=<folder> FLUTTER_ROOT=<flutter> flutter test test/pictures_test.dart`.

## 16. Each helper has its own face (asked for, drawn first and approved by the user on 2027-01-02)

- **A shape, a colour and two simple eyes,** and nothing else: no mouth, no cheeks. Twelve shapes: cat, drop, star, sprout, fox, acorn, ghost, robot, cube, owl, frog, egg. Mikuda keeps the blue flower; the Head of Design and its experts have six shapes of their own.
- **No two are alike.** A new helper or branch gets the first face nobody has. After twelve a shape comes again in another colour: 144 in all. Those from before keep theirs, unless two had the same.
- **The user chooses** in "List and notes", "Its face": a shape and a colour. What another one has cannot be taken.
- **The eyes say what it does:** they blink, look aside with three blue dots while it works, look with an amber mark when something waits for the user, and smile for five seconds when it is done. With less movement set in the system nothing moves. On the phone they only look aside.
- **The same everywhere:** list, chat, Planner, Work, the notches and the phone. Their bubbles have the same colour.
- Code: the shapes are once in `phone/lib/shapes.dart`; `src/character/own.rs` and `phone/lib/faces.dart` draw from it.
