# The script way: how Mikuda works in Photoshop

Chosen by the user on 2026-12-20, so that nobody must install a plugin, Adobe's developer tool or the Creative Cloud app. **Built, and tried in Photoshop 2027 (28.0.1) on a Mac.** The plugin ([plugin.md](plugin.md)) stays in `mikuda-skills` as a spare, with the same commands; Mikuda no longer talks to it.

## 1. The flow

1. The user shows a banner and says "make one like this".
2. The brain looks at it once, reads the recipes, and sends the whole design as one plan. Mikuda opens the script; it builds.
3. One check: it compares with the liked picture and fixes what it finds in one more plan.
4. Only if something is left that no command can do: the script ends, the bar says so for 3 seconds, and Mikuda uses the mouse like a human.
5. "The design is ready. You can check it.", with what is weak or was not done.

Later, "make the title bigger" opens the script again; it finds its own document by its layers. This is forgotten when Mikuda closes.

## 2. The parts

| Where | What |
|---|---|
| `mikuda-skills/photoshop-expert/plugin/` | The 29 commands, their checks, plans and the test. Shared with the spare plugin |
| `mikuda-skills/photoshop-expert/script/session.js` | Waits for plans, hears Stop, knows its document again |
| `mikuda-skills/tools/build.js` | Makes `script.js` (the one file) and `recipes/commands.md` (what the brain reads). **Run it after every change there** |
| `src/photoshop/` | Opens the script, talks with it, ends it, keeps the user's pictures |
| `src/hands/photoshop.rs` | The brain's `photoshop` tool: `read`, `steps`, `finish` |
| `src/guard.rs` | `only_design`, `design_started`, `design_over` |
| `open_photoshop` in `src/system/` | On a Mac the Photoshop that runs, else the newest; on Windows by the name Photoshop.exe |

## 3. The folder

`Mikuda/photoshop/` in the user's own data folder: `files/` has the pictures and what was saved, `run-<random>/` is one piece of work.

| File | From | What |
|---|---|---|
| `mikuda.psjs` | Mikuda | One line with the places and the last documents, then the script |
| `alive` | Mikuda | Changes every second. Still for 15 s: the script ends |
| `stop` | Mikuda | End now. Looked at about every 80 ms, also while a plan runs |
| `say-1.json`, ... | Mikuda | `plan` (steps), `test`, `bye` |
| `heard-1.json`, ... | Script | `hello`, each `step`, one `result` with the documents, `ended` |

## 4. What real Photoshop does

- Opening a script brings Photoshop in front, and it jumps there again a few times in the first seconds. Mikuda brings the user's window back for 8 seconds.
- If the user changes the app before the script starts, the start can get lost. Mikuda waits 12 s for the hello and tries once more, but only when it sees that Photoshop asks nothing.
- A script may not use the network, so a folder is used.
- While a script is open, Photoshop is busy and shows its own bar.
- With the Mac's screen locked, no script starts.
- **Photoshop asks before each script** (seen on 2026-12-21, Photoshop 2027 on a Mac): "You are about to load a JavaScript file. Are you sure you want to do this?…", with No (the main button) and Yes. It does not name the script. The script waits until the answer, which explains starts of 45 to 64 s. Mikuda reads the box through macOS's Accessibility, waits up to 3 minutes for an answer, and presses Yes itself only as `safety.md` 12i, rule 12 allows (Settings, Skills, "Press Yes for me"). In another language, or on Windows, the user presses Yes: there Mikuda cannot read the box yet.
- Some steps do nothing and give no error: pulling a layer to four corners (`transform` with `quadrilateral`, 8 forms tried). `layer.fit` moves the dots itself. So look at the picture, never only at "finished".
- Cutouts go wrong when other layers can be seen, or when the photo is small. The script hides the others; the recipe says to cut out large.

## 5. Not tested yet

Windows, Photoshop before 2027, the first-time question on a fresh computer, Stop in the middle of a background removal, a real brain making a design, Malayalam text.
