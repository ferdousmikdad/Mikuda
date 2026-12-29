# The tool server

Phase N4. Lets Claude Code, Codex and others see and use the screen through Mikuda. It speaks MCP, an open standard, under the name `mikuda`, started with `mikuda mcp`.

## 1. Tools, with our own names

| Tool | What it does | Gives back |
|---|---|---|
| `look` | Takes a picture of one monitor or all | The picture, its number, monitors, pointer, front window, open windows, and the things in the front window as text |
| `look` with `measure` | Measures up to 40 places on the screen as it is now, with no model. A point: its colour and how thick the line or shape there is. An area: its main colours with their share, and the size and line thickness of what is drawn on its background | Numbers in real pixels, no picture. Not in Background |
| `look` with `closer` | One part of the newest picture, bigger, for small text and small things | A picture with its own number; points on it go across that part |
| `act`, a click or typing | Compares the window just before and after | "Changed", "nothing changed" or "cannot tell". The same dead click is refused until a new look, and after two of them unless the window changed |
| `act` that pastes SVG code | One part of a design. The bar shows its name (from `<g id="Sidebar">`) while the model still writes it | Only words, no picture: the next part comes at once, and one look at the end is enough |
| `act` | Does one action from [action-loop.md](action-loop.md), or `steps`: up to 10 in order with one answer (phase F) | Done, refused and why, or waiting for the user |
| `draw` | Shows circles, boxes, arrows or words, or clears them | Done |
| `status` | Reads the state | The state, and whether a question is waiting |
| `stop` | Stops everything | Done |
| `remind` | Keeps a reminder in Mikuda itself, `about` and `when` ("in 20 minutes", "20:00", "tomorrow 09:00"). It touches no app and no screen. Only for the chosen brain, and only in what the person asks: not for helpers, daily jobs, repeats, Show only or Guide | Set, with the day and time, or why not |
| `job` | Offers a longer job on files. Only for the chosen brain (phase 11c) | Offered. The user confirms it with a click |

A job itself comes in by its own secret and gets other tools, only for files: `list`, `read`, `make_folder`, `move`, `write`, `change`, `recycle` (only notes it) and `now`.

- **No tool can confirm or resume.** Both need the user. The old version let a tool resume; that is closed now.
- `act` names the picture it was decided on. An old one is refused. Keys, waiting, opening and switching need none (phase F): Mikuda looks itself, without sending the picture, and every check still runs.
- `steps` holds up to 50 actions. Every step may point at the picture the steps were decided on, while the front window stays the same one at the same place (`safety.md` section 8); if it changed, the rest stop and a new picture is sent. A click may also give only a name, and Mikuda finds the one clear thing with that name in the newest list. Each step waits for the app to finish drawing; a new picture is taken only where a step has `expect`, brings up or switches a window, or comes before a click by name, and at the end. A window that comes to the front between steps stops the rest. In Show only, Guide and Background, only the first step may point at the picture. A step with no `expect` may be written as one short line, about 3 times shorter for the model to write: `keys l`, `type 12`, `click 0.512 0.300 canvas`, `click Save` (by name), `dclick`, `rclick`, `shift+click x y name` and `ctrl+click x y name` (no other key can be held), `drag x y to_x to_y name`, `move x y`, `scroll x y steps`, `wait ms`. It is turned into the long form and checked the same way. A step may also carry `expect`: words that must then be in the window title, the page address or a name in the list. Mikuda checks them with no model, waits up to 3 s, and stops the rest if they do not show. When the last check holds, the answer has the list but no picture. A step that is refused, or a window that comes to the front when no step asked for one, stops the rest, and the answer says which were done.
- `design` makes a design by hand in Figma, from up to 40 short lines: `page`, `colours`, `box`, `oval`, `text` and `svg`, with numbers in the page's own pixels. Mikuda drags each shape on the canvas, types each text, then types the exact size, colour, corners and place into Figma's panel, with nothing sent to the brain between. `svg` pastes code for icons, gradients, charts and small texts and types its place. Every click, drag and key is checked as any other (`safety.md`); it only works with Figma in front, and stops if the window moved. Not in Background, Show only or Guide. See `src/craft.rs` and `src/hands/design.rs`.

## 2. Rules of the pipe

- One message per line, as JSON, in on standard input and out on standard output.
- **Nothing else may ever be written to standard output.** One stray line breaks the connection. Notes go to standard error.
- `stop` must get through while an action runs. So keep reading while working, with up to 32 messages waiting. Waiting messages do not run after a stop.
- A message that wants no answer gets none, and never does an action.
- A broken line gets an error and does not spoil the next one.
- Answer with the newest protocol version both sides know.
- When the pipe closes, stop and let go of everything.

## 3. Lessons

- **Codex throws the picture away** if the same answer also has structured data. With a picture, send the facts as text.
- Some models refuse tool descriptions that say "one of these shapes". Describe the actions as plain optional parts, and check in our code that exactly one was given.
- A wrong monitor name must be an **error**. Never fall back to showing all screens.
- Refuse unknown parts of a request. Silently ignoring them hides mistakes.
- Full-size pictures are slow. Allow a size limit.

## 4. Errors the model can use

Say what happened and what to do next, in one sentence. For example: "The user took over. Stop and tell them." · "Waiting for the user to confirm on the screen." · "The screen changed. Look again." · "This screen can only be looked at."

## 5. How to test

- Start, list the tools, look, act and draw, all against the pretend desktop.
- Delete asks, and no tool can say yes. A stop arrives during a long action. Broken lines, a wrong monitor, an old picture.
- Read everything on standard output and check that each line is a proper message.
- By hand: a simple task from Claude Code and from Codex.
