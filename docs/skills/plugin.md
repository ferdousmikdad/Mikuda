# The Photoshop plugin

**Status:** the commands work in Photoshop 2027 on a Mac (2026-12-20). **The plugin is a spare since 2026-12-20:** Mikuda uses a script instead, see [script.md](script.md), and has no WebSocket any more (it was in commit c8b3d16). The commands in section 2 are the same for both. Lines marked **[check]** are beliefs to test in real Photoshop first.

## 1. What it is

A UXP plugin, Adobe's way for modern plugins: `manifest.json`, JavaScript, and a small panel that shows "Connected to Mikuda" or what to do. One plugin for Windows and Mac. Most work goes through Photoshop's `batchPlay`.

- Oldest Photoshop: the manifest says 2025 (version 26), but only 2027 (28.0.1) was tried. The user's Mac has 2027.
- No outside library unless needed.

## 2. The first 25 commands

| Group | Commands |
|---|---|
| Look | `document.read` (size, layers, places), `document.picture`, `fonts.list` |
| Document | `document.new`, `document.open_copy`, `document.save_copy`, `document.export` (PNG, JPG) |
| Make | `shape.box` (round corners too), `shape.ellipse`, `shape.line` (curved, dashed, arrow), `text.add`, `text.change`, `photo.place` (Smart Object) |
| Layers | `layer.move` (place, size, turn), `layer.order`, `layer.group`, `layer.copy`, `layer.delete` |
| Cut | `photo.cutout` (as a mask), `layer.mask`, `layer.clip` |
| Look of a layer | `style.set` (stroke, shadows, glow, bevel, colour and gradient overlay), `layer.blend` (opacity, mode), `layer.adjust` (hue, levels, curves), `layer.blur` |

Later: `text.depth` (3D by stacked copies), warp, perspective, patterns, brushes along a path, generative tools (they may cost the user credits: always ask).

**Rules for each command**
- Values are checked: type, smallest, biggest. An unknown command or value is refused.
- It answers with what is really there now: the layer's id, place and size.
- Sizes are pixels from the top left. Colours are `#RRGGBB`.
- Every command has a test that runs with a pretend Photoshop.

## 3. Plans: many commands at once

The brain sends a whole plan in one message. This is where the speed comes from.

```json
{
  "work": 41,
  "steps": [
    {"do": "shape.box", "as": "label", "x": 280, "y": 425, "w": 518, "h": 72, "fill": "#463A96"},
    {"do": "text.add", "as": "role", "text": "GRAPHIC DESIGNER", "font": "Poppins-Bold", "size": 46, "fill": "#FFFFFF", "center_in": "label"}
  ]
}
```

- `as` names a thing, so later steps can use it.
- A plan is one step in Photoshop's history, so one undo takes it back (tried). Making the document is apart.
- If a step fails, the plan stops and says which step, why, and what is there now. Never repeat a step that may have been done.
- Between steps it looks for Stop.

## 4. Adding a new effect

1. **Try a recipe first** (text file, no plugin change). Most effects are a mix of the commands above.
2. **If a command is missing:** do the effect by hand once. Photoshop can record it and give the code (Actions panel, "Copy As JavaScript", with developer mode on) **[check]**. Turn it into a command with named, checked values.
3. Add its test, its line in section 2, and a new plugin version.

## 5. The connection

A UXP plugin can only call out; it cannot wait for calls. So Mikuda listens and the plugin connects.

- WebSocket on `127.0.0.1:47613` only (`src/photoshop/`). The port is fixed, as the manifest must name it **[check]**. Mikuda listens only after the user pressed Connect once.
- The plugin has **its own secret**, as the Chrome add-on does. It opens nothing but the Photoshop line.
- First time: Mikuda shows a code, the user types it in the panel, once. The plugin keeps the secret in UXP's secure storage **[check]**.
- Refuse connections that come from a web page (check the origin).
- The manifest asks for as little as possible: this one address, and no full access to files if it can be avoided.
- Both sides say how they speak (`speaks`, now 1). If it differs, nothing runs. Change it only when the messages change.
- The plugin tells Mikuda its commands in words when it connects (`about.js`), so a new command needs no new Mikuda.
- **Messages to the plugin:** `plan` (steps), `test`, `stop`, `forget`. **Back:** `step` for each one done, then one `result`. Each carries its number, and the number of the work.

## 6. Safety

All of `docs/describe/safety.md` holds. Also:

1. **No free code.** No command runs JavaScript or raw `batchPlay` from the brain. Words in a banner, a web page or a file could trick a brain; this keeps it harmless.
2. **Never the user's original.** It works in a new document or a copy, and never saves over a file.
3. It changes and deletes only layers Mikuda made, unless the user asked for theirs.
4. Every message has the number of the work. After Stop or Esc twice, Mikuda sends nothing more and the plugin refuses the old number.
5. Files are read and written only in Mikuda's own folder, or where the user chose.
6. The user's hands: the plugin does not use the mouse. The user's hands are free in other apps, and a click, scroll or key in Photoshop pauses: `safety.md` 12i.
7. A change to `safety.md` is shown to the user first.

## 7. Known hard things

- Photoshop refuses commands while a dialog, a crop or text editing is open. Say "Photoshop is busy: close the open box".
- A missing font is silently replaced. Check `fonts.list` first, and say which font was used.
- Cutouts of hair are often not perfect.
- The old 3D tools are mostly gone. Use stacked copies.
- Menu names differ by language. Never find a thing by its English name.
- Adding the plugin: a `.ccx` file opens in Adobe's installer, which may warn about an unknown maker **[check]**.
