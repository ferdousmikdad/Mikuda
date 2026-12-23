# Skills: Mikuda knows an app the way an expert does

**[new, phase 12]** **Status:** S1 to S4 built (skill files, Settings > Skills, ready-made guides and taste, learning), and the leftovers: taste by voice, blanks, a skill as a file. Direct lines (but for Photoshop) and measuring are not built. The rules are in [safety.md](safety.md), section 12f.

## 1. In one minute

- A **skill** is a small folder for one app: how the app works, jobs that worked before, the user's taste, and sometimes a direct line into the app.
- When an app is in front, Mikuda loads its skill. A job that was done before runs again with **no brain**. A new job needs **one** plan from the brain instead of many looks.
- Skills come ready-made for a few popular apps. Mikuda learns more by doing, by watching the user once, or by reading an app's menus.
- **[new, 2026-12-19]** A ready-made guide the user never changed is replaced when Mikuda brings a newer one; a changed one is left alone. At most 5,000 letters of a guide go with one request.
- The user can read, change, turn off, delete and share every skill in Settings > Skills.
- A skill is knowledge, never orders. Safety is the same with or without one.

## 2. The four parts

Each skill is a folder in Mikuda's folder: `skills/<app>/`.

| Part | File | What is in it |
|---|---|---|
| Guide | `guide.md` | Where the menus and panels are, the shortcuts, the usual way to do common jobs. Plain words, short sections with headings, so only the part a job needs is sent |
| About | `skill.json` | Its name, its programs, words in a browser tab's title, whether it is design work, and on or off |
| Recipes | `saved-steps.json` for now | Steps that worked, shown under their app. With blanks for what came from the request: "make a frame {1 number} by {2 number}" |
| Taste | `taste.md` | The user's fonts, colours, spacing and style. One shared taste for all design apps, and each app may add its own |
| Direct line | `line.json` (not built) | Only for apps on the trusted list: which of Mikuda's fixed commands the app takes, and whether it is on. Off at first |

The guide and taste are written by us or by the user, never copied from another product's help.

## 3. Using a skill

1. A request comes. Mikuda notes the app in front, as it does now.
2. **A recipe fits** (same app, the request matches its words, every blank can be filled): it runs with no brain. Each step is checked as a brain's step is.
3. **No recipe fits:** the brain gets the parts of the guide that match the request, the taste, and the list of things on screen. It plans the whole job in one answer.
4. **A direct line is on:** the brain may use the app's commands instead of clicks ("make a frame 1080 by 1080", "set this text's font").
5. **Design work ends with one look.** A large, clear picture of the result, so the brain can check it and fix what is off, as F2 says.
6. **A step fails or the app changed** (a button was renamed or moved): the replay stops, the brain is asked once, and the recipe is fixed if the new way works: what the old steps did and what the brain did after them is offered with Keep. A recipe that fails twice in a row, with no better one kept, is forgotten. The skill notes how often each recipe worked.

Only the matching part of a skill is sent, so messages stay small and fast.

## 4. Learning a skill

| Way | How | Who says yes |
|---|---|---|
| Ready-made | Comes with Mikuda: Figma, Photoshop, Google Sheets first. More later: Chrome, Gmail, Excel, Word, File Explorer, Canva, VS Code | The user turns each on |
| By doing | After a job worked, the bar asks "I learned how to do this in Figma. Keep it?" | A click on Keep |
| By watching | "Watch me", then the user does the job once and says "done". Mikuda notes the shortcuts and the **names** of what was clicked | The user reads the recipe and clicks Keep |
| From the app | "Learn Blender": Mikuda reads the app's menus, buttons and shortcut keys from Windows and writes a first guide. It opens menus only, never runs a command | The user reads it and clicks Keep |
| By the user | Settings > Skills > New, or edit any file | The user |

Mikuda tells the user each time it saves something. Nothing is learned in private mode.

**[built, 2026-12-23]** How it works now:

- **"Watch me export as PNG"** (said, typed, or in Settings > Skills), do the job once, then "done". The job's words are what the user says later. The steps are shown in the chat with Keep and No.
- **What cannot be saved, with the reason said:** typed or pasted text, a drag, a click with a key held, a click on something with no name, going to another app, the same thing more than 3 times in a row, more than 30 steps. Only a job the brain did can have typed text, as a blank; see below.
- **"Learn this app"** or "learn Blender". On a Mac the menus and their shortcuts are read without opening one. On Windows each menu opens and closes by itself while it is read; an app with no menu bar gives only the buttons that show. The parts go into the app's guide as "Menu: File" and so on; learning again replaces only those. Menus with the user's own things (recent files, history, bookmarks, windows) are left out.
- Not on Linux yet.
- **Blanks** (`src/blanks.rs`). After "make a frame 1080 by 1350" worked and was kept, "make a frame 800 by 600" is done with no brain. A blank takes a number, a colour, a file format or a text, and only that kind. The very same words come first, then the saved request with the most words in common. A tab or a new line in typed text becomes a key press.
- **A skill as a file** (`src/skills/share.rs`). "Make a file" in an open skill writes `<app>.mikuda.json` in `shared-skills` in Mikuda's folder and shows it. "Choose a file" reads one: it is shown whole, with what was left out, and is added only on Add, off. An expert skill, which has a script, is not made into a file.

## 5. Taste

- Set in Settings > Skills > Taste, or by "remember that my brand colour is #FF5A36" (memory, phase 11b, marks it as design taste).
- The brain gets it with every design job and is told to follow it unless the request says otherwise.
- "Forget my taste" clears it.

## 6. Direct lines

A direct line skips the screen. The app does the work itself, exactly and at once.

| App | The way in | First commands |
|---|---|---|
| Figma | Mikuda's own small Figma plugin. The user adds it once in Figma (Plugins > Development > Import from manifest) and starts it when they want Mikuda to work in Figma | Make a frame, text, rectangle or ellipse; set size, place, fill, font, auto layout and spacing; duplicate; read the selected things; export a frame as PNG or SVG into Mikuda's folder |
| Photoshop | Mikuda's own small Photoshop plugin, added once by the user. Which way in (a plugin or Windows' own way of driving Photoshop) is decided when built, after trying both | Open a copy; resize; crop; select subject and remove background; change colour; export as PNG or JPG |
| Google Sheets | None at first. The guide, recipes and pasting a whole table at once are already fast. A direct line would need a Google sign-in, decided later | - |

How each plugin reaches Mikuda: through the door, like the Chrome add-on (`background.md`), with its own secret that opens nothing else. The plugin knows only the fixed list of commands. The brain picks a command and its values, never writes code.

## 7. Settings > Skills

A list of apps, each with: on or off, its guide, its recipes (how often each worked, when last used), its taste, and its direct line. Buttons: Learn an app, Watch me, New, Edit, Turn off, Delete, Export as a file, Add from a file.

A skill added from a file is shown in full before it is turned on, and its recipes keep only the allowed kinds of steps.

## 8. Measuring

Three design tasks are added to `test-tasks.md` (13 to 15), each timed by hand, with no skill, and with the skill. Say "faster" only after that table is filled.
