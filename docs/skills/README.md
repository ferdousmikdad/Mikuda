# Photoshop Expert: start here

Written 2026-12-20, so any new chat on any computer can go on from here. **State: section 5.** The code is in [mikuda-skills](https://github.com/ferdousmikdad/mikuda-skills).

## 1. In one minute

The user shows a banner and says "make one like this". Mikuda studies it, plans its layers, finds similar free photos, and builds a new, editable design in Photoshop with the user's own words, logo and photos.

| Part | Its job | Where it lives |
|---|---|---|
| **Brain** | Sees the banner, plans, checks the result | The AI the user connected (Claude, Codex, ...) |
| **Expert skill** | Knows how designs are made: the art director | New repo `mikuda-skills`, text files |
| **Script** | The hands: does each step in Photoshop exactly. Mikuda opens it by itself | New repo `mikuda-skills` |
| **Mikuda** | Gets, connects and tests the skill, keeps it safe | This repo |

## 2. Files

| File | Read it for |
|---|---|
| [script.md](script.md) | **How Mikuda works in Photoshop now:** the flow, the folder, what Photoshop does |
| [plugin.md](plugin.md) | The commands, and the plugin, which is now a spare |
| [expert-skill.md](expert-skill.md) | How to study a banner, the recipes, and both test banners |
| [quality.md](quality.md) | The goal, the score, all 7 test banners in order, and natural-looking photos |
| [install.md](install.md) | The new repo, the Skills tab, downloads and the Test button |

Also read `docs/describe/safety.md` (12f and 12i), `docs/describe/skills.md`, and phase 12 in `docs/describe/plans/roadmap.md`. This is S6 there, made bigger.

## 3. Decided by the user

1. **No trained AI model.** It must be small and run on any PC. "Training" means adding better recipes.
2. **Our own tool in Photoshop**, powerful, and ours to change at any time. First a plugin; since 2026-12-20 a **script that Mikuda opens by itself**, so that the user installs nothing. First the script, then the mouse like a human for what is left, one check, and then "the design is ready".
3. **A separate repo, `mikuda-skills`.** The main Mikuda is for everyone; who needs a skill gets it from there.
4. **In the Skills tab:** a Photoshop Expert button gets the skill; below it, a guide with a button for the plugin, step by step; at the end a Test button.
5. The goal is to do what an expert Photoshop user can do, to be early, and to be the best there is, as **instructor and tool** ([quality.md](quality.md)).

## 4. Suggested, not yet confirmed by the user

- The AI picks from fixed commands and never runs its own code in Photoshop.
- About 25 strong commands first, not 150 weak ones.
- Downloads are signed and checked; only our own repo at first.
- The small Photoshop guide stays in the main Mikuda. Expert replaces it when installed.
- The folder is `mikuda-skills`, beside this one.
- AI-made scenes when no photo fits, asking first each time.
- The score and the test order in `quality.md`.

## 5. Build order

Do one step, show the user how to try it, update this table, stop.

| # | Step | Done when | Status |
|---|---|---|---|
| P1 | Plugin with the first commands and its own test page | Every command works on a blank document in real Photoshop | 🟦 every command works in real Photoshop 2027; the panel itself was not loaded yet |
| P2 | Expert guide and the recipes for banner 1 | The plan for banner 1 reads right to the user | 🟦 written and made in real Photoshop with drawn stand-ins for the photos; waiting for the user's look |
| P3 | Mikuda works in Photoshop by script, and Test | Test shows every command; Stop works in the middle | 🟦 built, and tried in real Photoshop without Mikuda's own window; live tests 252 to 258 are open |
| P4 | Make banner 1, timed | The user says it is good; times are in section 7 | ⬜ |
| P5 | The other test banners, in the order of `quality.md`, then 3D, gold, neon and glass text | The first three pass the score | ⬜ |
| P6 | Get, Update and Remove in the Skills tab; the public repo | A fresh Mikuda gets it all with no terminal | 🟦 Get, Update and Delete are built, live tests 263 and 264 |

**Ask the user before:** creating the GitHub repo, pushing, or publishing a release.

## 6. Who does this already (looked up 2026-12-20)

Only their own pages were read. Nothing was run.

- **AI controls Photoshop:** many projects, some with over 100 commands, such as [photoshop-mcp](https://github.com/alisaitteke/photoshop-mcp) (MIT), [Photoshop-MCP-IMT](https://github.com/Immersive-Media-Technologies/photoshop-mcp-imt) and [pslab](https://github.com/dcvappliedtechnologyllc/pslab). **Clean rule 2: copy no code from them.**
- **Flat picture to layers:** tools such as [IntoLayers](https://intolayers.com/). They cut up the same picture.
- **Adobe:** showed a local way for outside AIs to edit open files, [private beta in early 2027](https://news.adobe.com/news/2026/11/adobe-transforms-creative-cloud-tools). Check its state before P3. Keep the skill free of plugin details, so another connection could be used.
- **Not found, in a short search:** anyone who studies a banner, finds similar photos and rebuilds it with new content.

So we win with better banners and easier setup, not with more commands.

## 7. Times (fill in at P4)

| Banner 1 | Plan | Photos | Photoshop | Check and fixes | All | Good? |
|---|---|---|---|---|---|---|
| By hand | | | | | | |
| Mouse and keys, small guide | | | | | | |
| Plugin, no expert skill | | | | | | |
| Plugin and expert skill | | | | | | |

Say "faster" or "better" only after this is filled.

## 8. Log

| Day | What |
|---|---|
| 2026-12-20 | Idea, search and plan written. Nothing built. The Mac used has Photoshop 2025 |
| 2026-12-20 | The user showed five more banners and set the goal: beat everyone. Added `quality.md` |
| 2026-12-20 | P1: the plugin's 25 commands, plans with Stop, and the Test page are written. 12 unit tests pass with a pretend Photoshop. **Not tried in real Photoshop:** the script version (`node tools/live.js`) opened Photoshop 26.5, which showed a box and was closed before the test ran. The panel was not loaded either: the UXP Developer Tool is not on this Mac |
| 2026-12-20 | P1 tried in **real Photoshop 2027 (28.0.1) on the Mac**, with `tools/try.sh`: all 25 commands work, the picture was looked at, and one undo takes back a plan (making the document is apart). **Found and fixed:** Photoshop puts the background in place of the empty first layer; it lets clipped layers go when the layer below is copied, so they are now put back after a copy, move, group or blur. **Not tested:** the panel with its Test and Stop buttons (needs the UXP Developer Tool), Stop in the real app, Photoshop older than 2027, Windows, a cutout of a real photo with hair, and writing such as Malayalam |
| 2026-12-20 | P2: `guide.md` (short enough to be sent whole), 7 recipes, `sources.md`, and `examples/hiring.json`, the whole plan for banner 1. Made in real Photoshop 2027 on the Mac: 82 steps in one plan, about 18 to 22 seconds, with no photo search or AI time in it. `layer.move` can now place a thing by its middle and its feet, as the width of a cutout is not known before. A brain has **not** used the guide yet: the plan was written by hand in a chat. **Not tested:** real photos, better fonts (only Arial and Arial Black were used), other sizes. How the brain gets a recipe's file belongs to P3 |
| 2026-12-20 | P3: the seven rules are in `safety.md` 12i, approved by the user. **Mikuda:** a WebSocket on `127.0.0.1:47613` (`src/photoshop/`), the code and the secret, a `photoshop` tool for the brain (`src/hands/photoshop.rs`) that reads recipes and sends plans, the pause when the user works in Photoshop (`src/guard.rs`), and a Connect Photoshop card with Test and Disconnect in Settings, Skills. `mikuda skill add <folder>` adds the expert skill until Get is built (P6). **Plugin 0.2.0:** `line.js`, a code box, and it tells Mikuda its own commands, so a new command needs no new Mikuda. A file is never replaced now. **No new library.** Checked: unit tests on both sides, and the plugin's real code against Mikuda's real line with a pretend Photoshop (`cargo test the_real_plugin_code -- --ignored`): Test, then the 82 steps of the example. **Not tested:** the panel in real Photoshop, so also not whether Photoshop allows this address, what origin it sends, and `secureStorage`; a brain using the tool; Windows |
| 2026-12-20 | **The script way, asked for by the user,** so that nobody must install a plugin or Adobe's developer tool: Mikuda opens our own script (`.psjs`) in Photoshop. Tried in real Photoshop 2027 on the Mac; **nothing is built in Mikuda yet**. **Works:** all 25 commands; the 82 steps of banner 1 in about 20 s with another app in front; a stop file is heard at once, one more step was done, ended in 0.7 s; one script that stays open and takes plans from a folder, three plans of 10 or 11 steps answered in 0.24 to 0.4 s; the user's open document was left alone. **Does not work:** a script may not use the network ("not permitted to access the network apis"), so the line of P3 cannot be used, a folder must do it. **Must be built around:** opening a script brings Photoshop in front, also with `open -g`; if the user changes app before it starts, it can be lost (6 of 6 ran with Photoshop in front, 4 of 6 when it was behind, one of them late), so Mikuda must wait for a sign that it started; while a script is open Photoshop is modal and ran no other script, so it must end when the work ends. **Not tested:** Windows, Photoshop before 2027, the first-time question on a fresh computer, Stop in the middle of a background removal |
| 2026-12-20 | **P3 is now the script way, approved by the user.** Built: `src/photoshop/` (a private folder in place of the WebSocket and the code), `finish` (the script ends, 3 seconds of notice, then the mouse), pictures of the user's own (Add pictures in Settings, Skills), `brand-colours` as a new recipe, one check in place of two rounds, and safety 12i written anew. **Found and fixed while building:** the filter for private numbers would have dropped lines from the list of commands; a pause made Mikuda forget its document. **In real Photoshop 2027 on the Mac:** hello after 4 to 8 s, Test with all 25 commands in 12 s, banner 1 in 18 s (82 steps, no AI time), a second script that knew the document again and changed it, and the end by itself 15 s after Mikuda was gone. That try used a small stand-in for Mikuda; Mikuda's own side was tested with a pretend Photoshop. **Not tested:** see `script.md`, section 5 |
| 2026-12-20 | **First banner with a real person and real products,** like one the user showed, in real Photoshop 2027 on the Mac: 103 steps in 65 s, from untouched free photos, with the skill's commands only. The plan was written by hand, **not by Mikuda's brain**, and sent by a stand-in. **Noticed by the user:** the man was too orange for a blue design. Now `photo.match` balances a photo's light (64 to 13, 0 is a match) and `document.picture` names photos that do not fit. Also new: `layer.fit`, `shape.ribbon`, `texture.add`, colour balance, cutting by points and from a plain ground: 29 commands, the Test passes with all. **Fixed:** a new layer could be clipped by the one before it; cutouts went wrong over other layers. **Weak:** the plant came smaller than asked; a person cannot hold a thing that is not in the photo. **Open:** Photoshop's question whether to run the script |
| 2026-12-21 | **The question before a script, and the designer as an agent, both asked for by the user.** Mikuda can press Yes on Photoshop's question for its own checked script (safety rule 12, approved by the user; off at first), and no longer opens a second script while the question waits. A design skill that is on has its own agent in the Agents list, "Photoshop Expert" here: Mikuda gives it the design work, it signs its answers, and its triangle sits on the flower while it works. **Not tested live:** the press in real Photoshop, live tests 259 to 262 |
| 2026-12-21 | **Get, asked for by the user now** so that they test as a user does. One packed file at a fixed commit, known by its SHA-256, in place of releases and a signing key: [install.md](install.md). Update is not built |
