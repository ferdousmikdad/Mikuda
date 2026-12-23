# Getting the skill: the repo, the tab and the Test

**Status:** Get, Update, Turn on, Test and Add pictures are built. Not tried live: live tests 264 and 316.

**How Get works now (2026-12-21), in place of the zip, the release and the signed catalog below:** `node tools/build.js` in `mikuda-skills` packs the skill into one file, `packs/photoshop-expert.json`. Mikuda (`src/skills/get.rs`) knows its address with the commit in it, its size and its SHA-256, and throws any other file away. So there is no key to keep, and nobody who gets into the skills repository can change what a Mikuda fetches. Only known file names are unpacked. The skill is off until the user turns it on.

**A new version of the skill:** build, test and commit in `mikuda-skills`, push it, then put the new commit, size and sum in `get.rs`, and run `cargo test the_pack_beside -- --ignored` and `cargo test the_real_pack -- --ignored`. It comes to users with the next Mikuda, where Settings, Skills offers Update.

**There is no plugin to install and no code any more:** section 2, step 2 is gone, as Mikuda opens its script by itself ([script.md](script.md)).

## 1. The repo `mikuda-skills`

```
mikuda-skills/
  README.md, LICENSE (MIT)
  catalog.json              every skill: name, version, files, fingerprints, oldest Mikuda
  photoshop-expert/
    skill.json              name, programs, version, commands it needs
    guide.md                how to work (short, always sent)
    recipes/*.md            one effect each
    sources.md              photos and fonts, and licences
    plugin/                 the plugin's source and its tests
  tools/                    makes the release, and checks it
```

It has its own `CLAUDE.md` with the clean rules of this one. A release holds the skill as a zip, the plugin as a `.ccx`, and the signed catalog.

**What goes where:** knowledge and the plugin there; buttons, downloads, the connection and all safety here.

## 2. What the user sees

Settings > Skills, a card **Photoshop Expert**: "Builds banners and posters in Photoshop from a picture you like."

1. **Get.** Shows the size and what is inside. Downloads, checks, and then the user turns it on.
2. **Connect Photoshop**, each line ticked when Mikuda can tell it is done:
   - Photoshop is installed, and new enough
   - **Download the plugin**, then **Open it**: Adobe's installer adds it
   - In Photoshop: Plugins > Mikuda
   - Paste the code that Mikuda shows
3. **Test.** Then: "Ready. Show me a banner and say: make one like this."

Later the card shows Update, Turn off, Remove, and Test again. Draw a picture of this card for the user first, as for other screens.

## 3. The Test button

In a new blank document, closed without saving at the end:

| Check | If it fails |
|---|---|
| Photoshop is open | Open Photoshop |
| The plugin answers, with the right version | Open Plugins > Mikuda, or update it |
| Text, a shape and a shadow can be made | Says which, and what Photoshop answered |
| A picture comes back | Says so |
| Stop stops a long plan | Skill stays off |

Photoshop's own closed documents and the user's open ones are never touched.

## 4. Safe downloads

- Only from our own repo, over https. No skills from others yet.
- The catalog is signed. Mikuda holds the public key; **the private key is never in a repo**. Where the user keeps it is to be decided.
- Each file's SHA-256 and size must match, or it is thrown away.
- Unpack only into `skills/photoshop-expert/`; refuse paths that leave it.
- Nothing is downloaded or updated without a click. Private mode: decide whether Get is allowed.
- A guide or recipe the user changed is never overwritten without asking.
- The skill is knowledge, never orders (`safety.md` 12f). It is sent to the brain marked as content.

## 5. Still to decide with the user

1. Is `mikuda-skills` public from the first day? Downloads without a sign-in need it to be.
2. Where is the signing key kept, and who makes a release?
3. Later: also offer the plugin in Adobe's own marketplace? Easier for users, but Adobe checks each version.
4. Is the expert skill free, or paid one day?

## 6. Going on from another computer

1. Pull this repo, and `mikuda-skills` beside it when it exists.
2. Read [README.md](README.md), then the file for the next ⬜ step.
3. Check that Photoshop is installed, and its version.
4. Say to the user what you understood, then build only that step.
