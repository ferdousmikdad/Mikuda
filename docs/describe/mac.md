# Mac

Phase N8. The old version was never tried on a Mac by us, so treat all of this as "should work".

## 1. Permissions

macOS asks for each, and each has its own page in System Settings:

| Permission | Without it |
|---|---|
| Screen Recording | No pictures |
| Accessibility | No clicks or keys |
| Input Monitoring | Cannot see the user take over, so **Mikuda must not act** |
| Microphone | Cannot hear |

- Check without causing a question. Ask only when the user presses a button in setup.
- macOS treats a changed, unsigned program as a new one, so the user may have to give permission again after every update. Signing needs a paid Apple developer account.

## 2. Screen

- macOS counts in **points**, pictures are in **pixels**. A Retina screen has 2 pixels a point. Inside Mikuda use pixels, and turn them into points at the last moment.
- With a Retina and a normal screen side by side, do not multiply every place by one scaling: the screens would overlap. Lay them edge to edge, in both directions, also left of and above the main one.
- Skip mirrored screens.
- A picture can leave out single windows, so Mikuda can stay visible. Use Apple's newer ScreenCaptureKit; the older functions are being retired.

## 3. Mouse and keyboard

- Put our own private number on each event, to tell it from the user's.
- Moving with a button held must be sent as a **drag** event, or apps ignore it.
- A double click needs its click count on each event.
- The key that says "delete" on a Mac is Backspace. There is also a forward delete. Both must ask first.
- Shortcuts use Command, not Ctrl.
- Type text as Unicode, one character at a time.

## 4. Watching the user

A listener that only reads. macOS **switches it off** if it is too slow. Treat that as "I cannot see the user's hands" and stop.

**The control test** (`src/control_check.rs`, in the setup's practice list). Until it passed on this Mac, `Abilities` is "no" and Mikuda does not act. It goes through the guard: Mikuda moves only the pointer to two places and checks that it arrived, then asks the user to move the mouse. It passes only when that real hand paused it. Nobody moving within 20 s, another program's input, or Stop do not pass. It is kept in the setting `control_checked`. Also each time Mikuda starts, it must have seen a real hand once before it acts. It does not check clicks and typing.

## 5. Windows on screen

- All window work must be on the program's **first** thread. Start the rest on another one.
- A floating panel that does not take focus, shows on every desktop and over full-screen apps, with no icon in the Dock.
- Such a panel cannot normally take typing. Allow it only for the text box.
- Window places count from the **bottom** left here, and from the top left elsewhere.
- If the monitors change, draw everything again.
- **Other screens (Spaces):** the normal window list has only the screen that shows. The full list also has hidden and closed windows, and macOS has no public way to tell them apart. Two private functions of SkyLight tell where a window is; they are looked up while running, only read, and without them the other screens are just not listed. A window under 200 x 200 points or without a title is left out.
- To go to one: press the line with exactly its title in the app's Window menu, bring the app to the front, and wait up to 2.5 s until the window is really in the list of the screen that shows.
- Control and an arrow only work as the system's shortcut if the arrow carries the "fn" and "number pad" marks, as a real key does. The user can switch them off in System Settings, Keyboard, Keyboard Shortcuts, Mission Control.

## 6. Needs its own Mac version

Open windows, selected files, Trash, undo, clock times for reminders, talk key, app list, voice library and one-at-a-time.

- **Names of things** (`src/system/mac/names.rs`): asked through Accessibility, 100 ms for one, 700 ms for a window with its menus. Chrome and apps made like it name what is in a page only after they were asked to, so the first look may have fewer names. What is in a field is never read.
- **Mikuda's own window is a Chrome with its own profile.** macOS takes it for the user's Chrome, so "open Chrome" and websites start the user's own beside it (`open -n`). It is never listed as an open window and closes with Mikuda.
- A minimized window is not listed; opening its app brings it back.

- **File actions** (`src/system/mac/files.rs`): the selection is asked of Finder's front window, so macOS asks once to let Mikuda control Finder. Moves never replace a file. Delete goes to the Trash; undo can put it back while Mikuda still runs. Zip and unzip use macOS's own `zip` and `unzip`; a zip with a name that climbs out of its folder is refused.
- **Voice ID** uses the same sherpa-onnx library as speaking. Its file is locked with CommonCrypto and a key kept in the Keychain, so a copy is useless elsewhere.
- **Start at sign-in** is a launch agent in `~/Library/LaunchAgents`, read at the next sign-in.
- **Tab answers a question** only when the watcher's tap may keep events from apps, which needs Accessibility. Without it the tap only listens, and only a click answers.
- **Background**: Chrome's helper file goes to `~/Library/Application Support/Google/Chrome/NativeMessagingHosts`, and Chrome is started with `open -n`, because Mikuda's own window is a Chrome too.

- **Downloads, the local AI engine and its models** are described for Windows and Mac together in [dependencies.md](dependencies.md).

## 7. Sound, songs, files and the notch

- **The Mac's own sound** (`src/system/mac/hear.rs`): ScreenCaptureKit, with the Screen Recording permission. Never the microphone, and never Mikuda's own voice.
- **Whether another app plays** (`devices.rs`): CoreAudio, macOS 14.2 or newer. It says that an app's sound runs, not how loud it is, so a silent video also counts.
- **The song** (`song.rs`): macOS gives every app's song only to its own programs. So only **Music and Spotify** are asked, by fixed AppleScript. A song in a browser gets the headphones and the dance, but no cover or buttons. Its name is shown only for YouTube, from the window's title, while its tab is the one that shows. macOS asks once for each app, and only after the user clicks a button of the player; before that the bar shows only "Music" or "Spotify". Spotify's cover is only a web address, so it is not fetched.
- **Watch mode** knows the file of the window in front from the app itself (`AXDocument`). An app that does not say it is noted as an app.
- **Finding files** looks in the home folder, then on other disks, but not on network shares, USB sticks, opened .dmg files or Time Machine. macOS may ask to allow Desktop, Documents and Downloads.
- **No real notch**: Mikuda's notch touches the screen's top edge, over the middle of the menu bar.
- **A real notch**: the face at its left, the words and Stop at its right. A long answer, the player, or words too wide hang below it. Buttons never move away from under the mouse.

## 8. How to test

GitHub can only show that it builds. Someone with a Mac must try: permissions from zero, two screens, takeover by key and mouse, Esc twice, Confirm, typing, voice.
