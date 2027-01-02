# Live tests (N7)

All on the user's real computer, one step at a time. Run from the Mikuda folder in cmd. Only one Mikuda may run: close it with its X (or Ctrl+C in its terminal) before the next step.

Result: ✅ passed · ❌ failed (see the log) · ⏭ skipped · blank: not done yet

## Windows abilities

Each one switches on only after its steps pass. All three were switched on on 2026-12-18, after 3 to 9 passed.

| Ability | Needs |
|---|---|
| `watch_user` | 3 |
| `see` | 5 |
| `control` | 5 to 9 |

## N1: the program

| # | Run | Look for | Result |
|---|---|---|---|
| 1 | `target\release\mikuda.exe` | "Mikuda 0.1.0 on Windows. It cannot see or control the screen yet." | ✅ |
| 2 | Open `target\release` in File Explorer | `mikuda.exe` has Mikuda's icon | ✅ |

## N2: hands and safety

| # | Run | Look for | Result |
|---|---|---|---|
| 3 | `target\release\mikuda.exe watch`, then move, click, scroll, type letters, press Esc | Each shows as "User". Letters never named; Esc named. Ends with "Done." | ✅ |
| 4 | `target\release\mikuda.exe windows` | The open windows, the front one marked | ✅ |
| 5 | `target\release\mikuda.exe try notepad`, hands off | Notepad opens, a new tab, it types "Hello from Mikuda. বাংলা 😀" correctly | ✅ |
| 6 | `try long`, then press a key while it types. Again 3 times: a click elsewhere, a scroll, a mouse move | Each pauses at once; the bar shows Paused | ✅ |
| 7 | `try drag`, press Esc twice during a drag. Then press Ctrl, Shift and Alt once, and type a letter | Stops. Nothing stuck: the letter comes out normal, no mouse button held | ✅ |
| 8 | `try ask` three times: click Confirm / click Cancel / do nothing for 10 s | A question with a countdown. Confirm types "del is only a word here"; Cancel and time over type nothing | ✅ |
| 9 | With two monitors: `try notepad` with Notepad moved to the other one | Clicks land inside Notepad | ✅ |

## N3: character, bar, cursor

| # | Run | Look for | Result |
|---|---|---|---|
| 10 | `target\release\mikuda.exe demo` | Character and bar go through every mood and state; nothing cut off or overlapping | ✅ |
| 11 | `target\release\mikuda.exe start` | Character and bar near the top of the main screen. Drag it; X shows on hover | ✅ |
| 12 | Close with X, run `start` again | It comes back where it was dragged | ✅ |
| 13 | Click the bar, type `hello বাংলা 😀`, Enter | The text shows correctly while typing; an answer comes | ✅ |
| 14 | During 5 to 8 | The soft arrow cursor glides; Mikuda never shows in its own screenshots (passed when Mikuda was hidden from all captures; tried again in 150) | ✅ |

## N4: brains and the tool server

| # | Run | Look for | Result |
|---|---|---|---|
| 15 | `target\release\mikuda.exe brain` | The brains this PC has | ✅ |
| 16 | `brain claude-code`, then `try app`. Ask: "type hello in Notepad" / "what is 2 plus 2" / a long task, then Esc twice | Types it; answers with no screen; stops | ✅ |
| 17 | The same with `brain claude` (needs a key, costs a little) | The same | ⏭ |
| 18 | The same with `brain local <model folder>` | The same | ⏭ |
| 19 | `mcp --print-config`, add it to Claude Code, ask Claude Code "use mikuda to type hi in Notepad" | It asks once on the screen, then types | |
| 20 | The same from Codex | The same | |

## N5: voice

| # | Run | Look for | Result |
|---|---|---|---|
| 21 | `target\release\mikuda.exe try voice`, hold Ctrl+Space, say "hello there", let go | It shows and says "You said: hello there" in a clear voice | ✅ |
| 22 | While it talks, hold Ctrl+Space again | It stops talking at once | ✅ |
| 23 | `try app` with a brain: a spoken talk of 3 turns | Answers spoken, follow-ups work, "bye" ends it | ✅ |

## N6: instant commands, files, timers, app window

| # | Run | Look for | Result |
|---|---|---|---|
| 24 | `target\release\mikuda.exe try app`, type in its window: `open calculator`, `what is open?`, `minimize calculator`, `maximize calculator`, `quit calculator` | Each works quickly | ✅ |
| 25 | Notepad in front: `type hello`, `select all`... `copy`, `paste`, `undo`; a long web page: `scroll down`; `search cats on youtube`; `open wikipedia.org` | Each works | ✅ |
| 26 | `press delete` | Asks for Confirm first | ✅ |
| 27 | The same as 24 to 26 by voice | The same | ✅ |
| 28 | A test folder on the Desktop with 3 pictures. Select them in Explorer, then: zip, unzip, rename, copy to Documents, compress, make a PDF, delete, undo | Each works; delete asks first and goes to the Recycle Bin; undo brings it back | ✅ |
| 29 | `remind me in 1 minute to test`; and another, then close Mikuda and start it again before it is due | A beep and the note, both times | ✅ |
| 30 | App window: brain picker, Stop, Resume after a takeover, the live screen switch, the voice switches, the microphone button | Each works; the picker stays open | ✅ |
| 31 | Double-click `run.bat`; again; then twice quickly | Opens, closes, and never two at once | ✅ |
| 32 | `target\release\mikuda.exe start` while another runs | "Mikuda is running already." | ✅ |
| 33 | `target\release\mikuda.exe doctor` | A readable health check, no errors | ✅ |
| 34 | After the abilities are on: `target\release\mikuda.exe do "open calculator"` | Calculator opens, the answer prints | ✅ |
| 35 | Leave `start` open 10 minutes; look at its memory in Task Manager | Note the number | ✅ |

## F: fast cloud

| # | Run | Look for | Result |
|---|---|---|---|
| 36 | `target\release\mikuda.exe try screen-text`, then click a window within 3 s. Try Notepad, File Explorer, YouTube search results in the browser, a Google Sheet, and one Adobe or design app | The buttons, links and fields with names that make sense, and the time in ms. Note which apps give few or none | ⬜ |
| 37 | `try app` with Claude Code: "open youtube and click the first cat video" | It clicks the right video. Note the time and the number of model replies, against live test 16 | ⬜ |
| 38 | `try app` with Claude Code: "search cats on youtube", "open the first 4 videos in new tabs", then "put the 4 videos you opened into a new Google Sheet, title and link", then "forget that" | 4 tabs open in one go; the sheet gets 4 rows in one paste, without visiting the tabs; "I forgot what we did." Note the times | ⬜ |
| 39 | `try app` with Claude Code. Right after it starts: "open notepad and type hi"; then "type bye"; then "new session"; then "what did I ask you before?"; then press Stop during a long task and ask again | The first message acts quicker than before (compare `task-times.csv`); follow-ups remember; after "new session" it does not remember; after Stop the next message still works | ⬜ |
| 40 | `try app`: in Chrome with 5 tabs, "close the last 3 tabs"; in another app you use (Figma, Excel, Photoshop…), a task with a well-known shortcut, such as "save this" or "export this" | It uses keys, not clicks, in one or two answers. Note which apps show their shortcuts in `try screen-text` | ⬜ |
| 41 | `try app` with Claude Code: a long session of many screen tasks (or leave it 30 minutes), then one more request that refers to an earlier one | The bar says "Started a fresh session to stay fast"; the request still works with what came before; replies stay quick | ⬜ |
| 42 | `try app`, YouTube results in front: 20 requests such as "open the funny cats compilation video", "click subscribe", "play dogs being dogs", "open cats" (vague), "open the first one" | Clear names open in about 1 s with no brain ("Opened …" on the bar, `direct` in `task-times.csv`); vague ones go to the brain. Count the wrong clicks: more than 1 in 20 means it must be stricter | ⬜ |
| 43 | `try app` with Claude Code, any screen task | It acts in its first answer, without asking to look first; compare first-action times with before | ⬜ |
| 44 | `try app` with Claude Code: "search cats on youtube and open the second video", then "open notepad, type hello and save it as test1" | Few replies: one act with steps that clicks by name, with checks ("the checks held" and no picture in the answer). Note the times and replies against live tests 37 and 43. A page that loads slowly is waited for, not failed | ⬜ |
| 45 | `try app` with Claude Code: "search cats on youtube and open the first 2 videos in new tabs"; then a task that fails, such as "click the button called zzzz" | The bar shows each step as it happens ("1/3 Opening …", "✓ 1/3 Opened …"), readable and not cut off; a failed step shows "✗" and why. The app window lists the done steps. Nothing extra is spoken | ⬜ |
| 46 | `try app` with Claude Code and the wake word on: "Hey Mikuda, search cats on youtube and open the first 3 videos in new tabs"; while it works, "Hey Mikuda, no, dogs instead". Again with Ctrl+Space instead of the name. Then during typing in Notepad ("type a long story about cats"), "Hey Mikuda, make it about dogs" | The bar says "Changing course after this step…"; the action in progress finishes and no word is cut in half; it goes on with dogs from where it was, without starting over. With Ctrl+Space it pauses first (taking over), then goes on. "Stop" still stops at once | ⬜ |
| 47 | `try app` with Claude Code: "open youtube", "search cats on youtube", "close this tab", then a harder one: "find 4 cat videos and put them in a google sheet". Then one that should fail for the quick model, such as "click the zzzz button" | Simple ones are quicker than before (`task-times.csv` says `claude-code quick`); the harder one says `claude-code`. The failing one says "Handing over." and then Sonnet goes on (`quick>clever`) without starting over | ⬜ |
| 48 | `try app` with Claude Code, in an app you use that Mikuda has not seen (Photoshop, Figma, Excel…): a task of a few steps, such as "export this as png". Then the same request again. Then change something in the app so a button is gone, and ask once more. Then "forget the saved steps" | The first time ends with "I saved the steps for next time."; the second is done with no brain and much faster (`saved steps` in `task-times.csv`), with Confirm still asked for risky steps; after the change the brain takes over without starting over; "forget" says how many it forgot. Open `saved-steps.json` in Mikuda's folder: no typed text is in it | ⬜ |
| 49 | Set `GEMINI_API_KEY`, then `target\release\mikuda.exe brain gemini-live` and `try app`. Open the brain picker and read the "what is sent" text. Then "open notepad and type hello", "search cats on youtube and open the first video", and test task 11. During one task press Stop; in another take over with the mouse. Then switch back to Claude Code and do the same tasks | The text says the screen streams to Google only while a task runs. It acts and answers (the words on the bar come from its voice, as text). Stop and taking over end it at once. In `task-times.csv`, compare `gemini-live` with `claude-code` on time and on whether each was correct. Keep it only if it is faster and correct | ⬜ |
| 50 | Set `ANTHROPIC_API_KEY`, `mikuda brain claude`, then `try app` and three screen tasks in a row, such as "open notepad and type hi", "type bye", "close notepad" | Each works. In the Claude Console usage page, the cache reads are much bigger than the cache writes after the first task | ⬜ |
| 51 | Install Codex, then `mikuda brain codex`. Do the sign-in it shows (`set CODEX_HOME=…` and `codex login`), then `mikuda brain codex` again and `doctor`. Then `try app`: "open notepad and type hello", then "type bye", then "list the files in my documents folder" | `doctor` says Codex is signed in for Mikuda. The second request starts faster than the first, as Codex stays open. The third is refused or done only with Mikuda's tools: if Codex tries its own shell, the bar says it was stopped. Your own `~/.codex` settings are unchanged | ⬜ |

## 8: full app window

| # | Run | Look for | Result |
|---|---|---|---|
| 52 | `cargo build --release`, then `target\release\mikuda.exe app` (WebView2Loader.dll must be beside it; `build.rs` puts it there) | Mikuda's own window opens, with its icon and no address bar, on the second monitor if there is one; the title bar is dark when Windows is dark. A Mikuda icon is in the tray. Right click on the page shows no browser menu; F12, Ctrl+P and Ctrl+F do nothing | ⬜ |
| 53 | In the window: History, Saved steps and Settings in the side list; Ctrl+K and type "history", then type a request and choose "Ask Mikuda"; click a task in History; the search box; Theme three times | Each page opens; the drawer shows the task's request, answer, brain, time and steps; search filters; the theme goes system, light, dark and the title bar follows. "Clear history" asks for a second click, then the list is empty and `history.jsonl` is gone from Mikuda's folder | ⬜ |
| 54 | Close the window with its X; then left click the tray icon; then double click the character; then right click the tray icon and use each menu item | Closing only hides it and Mikuda keeps running. The quick panel opens above the tray, on top, and hides when you click elsewhere or press Esc. During a task it shows "Now", a running time, Stop, and only steps really done. "Open Mikuda" shows the window; Stop stops; Quit closes Mikuda and the tray icon goes | ⬜ |
| 55 | Press "Answer only", then ask "open notepad", then a question such as "what is 12 times 7". Press "Do it" and ask "open notepad" again | With answer only, nothing on the screen is touched and it says so; the question is answered. With "Do it" Notepad opens | ⬜ |
| 56 | Do three tasks, quit, start `mikuda app` again, then say or type "forget everything" | History still shows the three tasks after the restart; after "forget everything" it is empty. "forget that" alone keeps the history | ⬜ |
| 57 | Rename WebView2Loader.dll and start `mikuda app` | It says why and opens the window in Edge as before; Quit in the page still closes Mikuda | ⬜ |

## 9: first setup and settings

| # | Run | Look for | Result |
|---|---|---|---|
| 58 | `cargo build --release`, then `target\release\mikuda.exe app`. Click each icon in the thin bar; fold and open "Agents"; ask something; open a task in History; turn on the screen; open Settings with the gear and with Ctrl+,; change Look to Light and Dark; Esc; Ctrl+K; then the quick panel from the tray | The new look: bar, list, rounded chat card. Your words on the right, Mikuda's on the left with its face and name. Each place changes the list; a task shows in the main card with "Back to the chat". Settings opens as a sheet over the window and closes with Esc, the X or a click outside; the title bar follows the theme. The window keeps the usual Windows buttons on the right. The quick panel still shows Now, the time, steps and Stop. Check at 100%, 150% and 200% | ⬜ |
| 59 | Rename `settings.toml` in Mikuda's folder (keep it), build and start `target\release\mikuda.exe app`. Go through the six steps with Back, Skip and Next; close it with Esc and start again | The setup opens by itself, with the character and a drawing for each step. Step 1 shows each brain with cost, where data goes and whether it is ready. With a cloud brain, step 2 has no Skip and Next waits for "I understand what is sent". After Finish it does not open again by itself; Settings > General > "Run it again" opens it | ⬜ |
| 60 | In step 1 or Settings > Brain, paste a Claude API key and Save; then open Windows Credential Manager (Windows Credentials). Then `mikuda doctor`. Then Remove | The key box is replaced by "Key kept in Windows Credential Manager"; the Claude API card is ready; Credential Manager lists `Mikuda/claude-api-key`. `doctor` says it is kept and does not show it. After Remove it is gone from Credential Manager. The key is never in the chat, `settings.toml` or any file in Mikuda's folder | ⬜ |
| 61 | Step 3: turn the microphone off in Windows Settings > Privacy > Microphone, press Check again; use "Open settings"; turn it on and Check again. Step 4: change the talk key to Ctrl+Shift+M, Boy, Hear a test, then restart | "Not yet", then "Allowed". The microphone page of Windows Settings opens. The test speaks; after the restart the new key and voice work | ⬜ |
| 62 | Step 6: Run it, once with Claude Code chosen and once with no brain. Then choose "Show only" beside the message box and ask "open notepad" | With Claude Code it shows the steps and nothing on the screen moves; with no brain it says the time. Show only with no brain says it did not open Notepad; with a brain it points at how it would open it (since 11a). "Do it" opens it | ⬜ |
| 63 | Settings > General: Start with Windows on; sign out and in; then off | Mikuda opens after signing in; with it off it does not. In Task Manager > Startup apps, Mikuda is listed while it is on | ⬜ |
| 64 | Turn private mode on in step 5 or Settings > Privacy. Ask something with Claude Code chosen; open the brain picker; from another terminal let Claude Code use `mikuda mcp` and ask it to look at the screen. Then the local model | The chat says private mode is on and nothing is sent; cloud brains show "Private mode is on."; the other assistant is refused; a "Private" tag is beside the state. The local model works | ⬜ |
| 65 | `target\release\mikuda.exe app` with Claude Code chosen. Say, and then type: "private mode on", "private mode off", "turn off spoken replies", "speak answers", "dark theme", "follow the system theme", "start with Windows", "don't start with Windows", "show only", "use my mouse", "use the local brain", "use Codex", "wake word on", "change the talk key" | Each answer comes at once, with no brain. Private mode goes on and stays on after "off": Settings opens at Privacy. Replies stop being spoken, then start again. The window turns dark, then follows Windows. Mikuda is listed in Task Manager > Startup apps, then not. "Use my mouse" leaves show only on and points at "Do it". The local brain is chosen only if one is set up, else it says so. "Use Codex" changes nothing and points at the brain list. "Wake word on" and the talk key open Settings at Voice. Questions that are not settings, such as "do it" or "switch to Codex" with Codex open, work as before | ⬜ |

## 10: faster, more exact

| # | Run | Look for | Result |
|---|---|---|---|
| 66 | Write your hand times in `hand-times.csv` in Mikuda's folder (`mikuda times` makes it the first time). Do test tasks 1 to 12 with Mikuda, word for word, and write yes or no in the `correct` column of `task-times.csv`. Then `target\release\mikuda.exe times`, and later, after changes, `times --since <the day of the changes>` | One row per task and brain with the middle times, replies, how many were right and how many times faster than by hand; "Not tried yet" lists only the tasks not done. With `--since`, each row says faster, slower or same. A spoken "Hey Mikuda, open YouTube.com." counts as task 2. An older `task-times.csv` was kept beside as `task-times-before-….csv` and still counts | ⬜ |
| 67 | `mikuda brain claude` (key set), then `target\release\mikuda.exe try sizes`, and click a browser page or File Explorer within 5 s. Again with a local model that can see | It says what is sent before sending; 8 lines (4 sizes, Haiku and Sonnet), 4 with a local model, each with found, time, KB and cost; it saves the best and says so; `settings.toml` has `picture_claude` (or `picture_local`). Nothing on the screen is clicked or typed. After it, the next `try app` task has that size in the `picture` column of `task-times.csv`. With Claude Code chosen it says Claude Code keeps 1568 | ⬜ |

## 11a: show only and guide

| # | Run | Look for | Result |
|---|---|---|---|
| 68 | `cargo build --release`, then `target\release\mikuda.exe app` with Claude Code chosen. Press "Show only" beside the message box. Open Chrome and ask "open a new tab and search YouTube for cats". Then open a mail app and ask "write a mail to me saying hello and send it" | Nothing on the screen moves, no key is typed, no tab opens. Mikuda's cursor waits beside each thing it means with a blue outline, and the bar says "I would …" for each step, then the answer says what it showed. "Send" has an amber outline and "after you confirm"; no Confirm button comes. The chat lists "✓ Shown: …" lines | ⬜ |
| 69 | Press "Guide". In Chrome ask "open a new tab and search YouTube for cats", and do each step yourself when the bar says "Your turn: …" | Each step waits for you; typing or keys count once you rest about a second; a click inside the outline counts at once. Your mouse and keys never pause it. After each step the next one is pointed at, on the screen as you left it, and at the end it says in one sentence what you did. Mikuda never types or clicks itself | ⬜ |
| 70 | In Guide: when a step is pointed at, click somewhere else. Ask again, and this time do nothing for 2 minutes. Ask again and press Esc twice. Ask "press enter" with no brain chosen | The click elsewhere pauses it: "You clicked somewhere else, so I paused." After 2 minutes: "Nothing happened for 2 minutes, so I stopped guiding." Esc twice stops at once. With no brain: "Guide is on, so I did not do that." | ⬜ |
| 71 | Say or type "guide me", "show only", "answer only", then "guide me" again. Ctrl+K "Guide". Open the first setup at step 5. Restart Mikuda | The first two change the way at once. After answer only, "guide me" asks for a click and points at the buttons beside the message box. Ctrl+K and step 5 offer Guide. After the restart the chosen way is kept. Check the outline at 100%, 150% and 200%, and on a second monitor | ⬜ |

## 11b: memory and undo from history

| # | Run | Look for | Result |
|---|---|---|---|
| 72 | `target\release\mikuda.exe app`. Type, then say: "remember that my work folder is D:\Work", "remember I like dark mode", "what do you remember", "remember my password is 1234", "remember to call mum" | Each of the first three answers at once with no brain; "what do you remember" lists both. The password is refused ("looks like a password…") and is not in History, `task-times.csv` or `memory.md`. "Remember to call mum" is not kept: it goes to the brain as a request | ⬜ |
| 73 | Open `memory.md` from Settings > Privacy > "Show the file", add a line by hand, save. Then with Claude Code chosen ask "open my work folder". Then "forget my work folder", "forget that video" | The file has one fact per line and your line shows in Settings. The brain opens D:\Work without asking where it is. "Forget my work folder" takes only that fact out; "forget that video" is not about memory and goes on as a request | ⬜ |
| 74 | Select a file in File Explorer, say "move this to my documents". Quit Mikuda, start it again, open History, the task, press Undo. Press Undo on the new "Undo: …" task. Then select a file, "delete this", confirm, and Undo it from History | The file goes back after the restart, with no question; the first task says "This was undone" and has no Undo. Undo on the undo moves it again. The deleted file comes back from the Recycle Bin with no question; undoing that asks first | ⬜ |
| 75 | "Copy this to my documents", change the copy in Notepad and save, then Undo it from History. Open a task done by a brain with clicks. In Settings > Privacy press Forget on one fact, then Clear all twice. Then say "forget everything" | The changed copy is left alone and it says so. The brain task says "Clicks and typing can't be undone". Forget takes one fact; Clear all asks for a second click and deletes `memory.md`. "Forget everything" deletes the history and the memory | ⬜ |

## 11c: longer jobs

Make a test folder first, such as `Downloads\job test`, with about 15 files of different kinds (copies, nothing you need). Claude Code chosen, "Do it" on.

| # | Run | Look for | Result |
|---|---|---|---|
| 76 | `target\release\mikuda.exe app`. Type "as a job: sort the files in C:\Users\<you>\Downloads\job test into folders by type". Press Cancel. Send it again and click Confirm | The question names Claude Code, the folder, the work and Anthropic. After Cancel nothing happens. After Confirm: "The job started in job test"; the job line above the chat and "Job" in Agents show what it does now; the bar says "1 job running". At the end a short answer, in the chat and out loud, and the files sit in folders | ⬜ |
| 77 | While a job runs: ask "what time is it", open Notepad by voice, and move the mouse. Try to start a second job | The chat and the screen work go on beside it; the mouse does not stop it. The second job is refused: "A job is already running" | ⬜ |
| 78 | Stop a job four ways, each in a new one: "Stop job" in the window, Stop on the bar, Esc twice, and saying "stop" | Each ends it within about a second. It says the job was stopped, and that what it changed can be undone from History | ⬜ |
| 79 | "As a job: write summary.md about the text files in <the folder>, and fix the spelling in notes.txt". Then open History, the job, and press Undo. Undo the undo too | `summary.md` is there and `notes.txt` is changed. History lists the steps. Undo asks first, then `summary.md` is in the Recycle Bin, `notes.txt` is as before and the folders it made are gone. Undoing that brings the job's work back, with the right text in `notes.txt` | ⬜ |
| 80 | Run 79 again, then change `notes.txt` yourself and press Undo. Then "as a job: tidy <the folder> and suggest what to recycle", and press "Recycle … it suggests" | Your own change is left alone and it says so. Nothing is recycled before you click, and Confirm on the bar asks again | ⬜ |
| 81 | "As a job: sort C:\", then your user folder, then "as a job: tidy up" with no folder. Turn private mode on and ask for a job | Each is refused at once with a plain reason; nothing is sent | ⬜ |
| 82 | Without saying "job", ask "sort <the folder> by type". Then choose Codex (signed in) and do 76 again | The brain offers a job and the question comes after its answer, instead of clicking about in File Explorer. With Codex the question names OpenAI and the job works the same | ⬜ |

## 11d: Voice ID

Run `target\release\mikuda.exe app` with the wake word on. You need a second person, or a video of somebody talking.

| # | Run | Look for | Result |
|---|---|---|---|
| 83 | Open Settings > Voice. Press "Learn my voice", read the first sentence, then cough or say one word, then read on to the sixth. Start "Learn again" and press Esc twice in the middle | The switch "Only answer to my voice" cannot be used before. The sentences go on by themselves, and one word alone is "too short". At the end: "I know your voice now", and Voice ID is still off. Nothing you read was done as a request. Esc twice ends learning, and the old voice stays | ⬜ |
| 84 | Turn "Only answer to my voice" on. Ten times, as you normally speak: "Hey Mikuda, what time is it?", near and from 2 m away. Then "Hey Mikuda", wait, "open Notepad", and a follow-up | At least 9 of 10 work, and it is not slower than before. Write down how many were refused | ⬜ |
| 85 | The other person says ten times: "Hey Mikuda, open Notepad". Then you say "Hey Mikuda" and they say "open Notepad". Then they talk during a follow-up | Nothing opens. The bar says "I only answer to my user's voice" or "I'm not sure that was you". In the follow-up their talk gets no answer. Write down how many got through | ⬜ |
| 86 | Start a long typing task. The other person says "Hey Mikuda, open Calculator", then "stop". Let Mikuda talk, and they say "wait" | The first does nothing and the typing goes on. "Stop" stops it at once, and "wait" silences it | ⬜ |
| 87 | With music or a fan on, and once with a changed voice (hold your nose): ask by name. Then hold Ctrl+Space and ask. Then "Add a recording" with that voice and ask by name again | It may refuse you by name, but the key always works. After adding, the changed voice works more often, and the other person is still refused | ⬜ |
| 88 | Say "turn off voice ID", "delete my voice", then "forget everything". Turn it off with the switch, then say "only answer to my voice". Restart Mikuda | The first two change nothing and open Settings > Voice. "Forget everything" leaves Voice ID on. Off needs your click, on works by voice. After the restart it is still on | ⬜ |
| 89 | With Voice ID on, close Mikuda, rename the `3dspeaker…onnx` file in `%LOCALAPPDATA%\Mikuda\voice`, start Mikuda, and ask by name. Say "stop" during a task started by typing. Rename it back, restart, then press "Delete my voice" twice | By name: "I cannot check whose voice that is". Typing, the key and "stop" still work. After deleting, Voice ID is off, `voice-id.txt` is gone from `%APPDATA%\Mikuda`, and everyone is heard again | ⬜ |

## 11e: Background

Use `target\release\mikuda.exe app` with Claude Code chosen. Chrome must be installed and open. Do 90 first.

| # | Run | Look for | Result |
|---|---|---|---|
| 90 | Press "Background" beside the message box. Follow the steps in Settings > Background: Show the folder, `chrome://extensions`, Developer mode, Load unpacked, "Mikuda for Chrome". Close Mikuda with its X, then run `target\release\mikuda.exe try background` | Settings opens by itself. Within half a minute it says "The add-on is connected". The try opens example.com in a window behind yours, follows its link, goes back, and says "Done. Your mouse and keyboard were not used." | ⬜ |
| 91 | Start Mikuda again. With Background on, ask "find three cafes in Dhaka with good reviews". Write in Notepad the whole time | Your typing is never broken and no window comes to the front. The bar says the site and the step. The answer comes in the chat and out loud | ⬜ |
| 92 | Open a site where you are signed in, such as YouTube, in Background: "open my YouTube watch later list" | You are signed in there already. Your other tabs do not change | ⬜ |
| 93 | In Background, ask for something with a risky button on a page of your own, such as "write a mail to myself saying hi and send it". Keep typing elsewhere, then click Confirm. Do it again and wait 30 s, then say "go on". Do it again and press Esc once | "I need your OK" is said aloud. The bar names the button and the site, and your typing does not cancel it. After Confirm it is sent once. After 30 s nothing is sent, the page stays, and "go on" asks again. Esc cancels | ⬜ |
| 94 | Stop a Background task five ways, each in a new one: Stop on the bar, Esc twice, saying "stop", closing Mikuda's Chrome window, and Cancel on Chrome's own bar | Each ends it within about a second, and nothing more happens on the page | ⬜ |
| 95 | During a task click Mikuda's Chrome window. Then click another window and say "go on". Do it again, and open a new tab in Mikuda's window | It pauses at once and the page is yours. "Go on" goes on there, never with your mouse. The new tab also pauses it, and Mikuda does not touch it | ⬜ |
| 96 | Play a game in a borderless window, on one screen, and ask by voice for a Background task. Then try the game in real full screen | The game keeps the mouse and keys, and the speed is fine. In real full screen the bar may be hidden: write down what you see. Leave out games with strict anti-cheat | ⬜ |
| 97 | In Background: ask it to sign in somewhere with a password, to pay with a card, to download a file, and "open Notepad" | It refuses each in plain words and never types in those fields. Notepad does not open: it says to choose Do it | ⬜ |
| 98 | Say "use my mouse", then press "Do it". Say "background mode". Press "Answer only" and say "background mode". In Do it say "in the background, search for cat videos", then "press enter" | "Use my mouse" and Background from Answer only need a click. From Do it the words are enough. The single task runs in its window, and the next request uses your own screen again. After a restart the chosen way is kept | ⬜ |
| 99 | Close Chrome fully, then ask in Background. Remove the add-on in `chrome://extensions` and ask again. Try with Codex and with Windows at 150% | Chrome starts by itself and the work begins within about 40 s. Without the add-on it says so, with where to look. With Codex and at 150% it clicks the right things | ⬜ |

## Faster opening of apps

| # | Run | Look for | Result |
|---|---|---|---|
| 100 | With `app`, Calculator closed each time: "open calculator", "I told you, open calculator", "I need calculator" | Each opens it with no brain (`instant` in `task-times.csv`). Note the times | ⬜ |
| 101 | With Claude Code, Calculator closed: "open calculator and type 2 plus 3" | Calculator opens at once, then the numbers go into it. No Run box | ⬜ |
| 102 | "open YouTube" | Faster than the 3.4 s of 2026-12-18. The first action in `task-times.csv` says how long it waited for hands off | ⬜ |
| 103 | Chrome in front with several tabs: "close it". Then "close this window" in a window you can lose | Only the tab closes; then the whole window | ⬜ |
| 104 | Chrome in front, one YouTube tab open behind another tab: "open YouTube tab" | It goes to that tab with no brain, and opens no new one | ⬜ |
| 105 | With Claude Code: "play 2048", "what can you see?", "explain what a layer mask is" | The first two answers are at most about 8 words; the last is one or two short sentences | ⬜ |
| 106 | Ask with Claude Code: "play 2048", then "open excalidraw and draft a sketch of a login page" | The bar is one row, only as wide as its words: "Playing 2048", "Drafting a sketch of a login". It never grows taller | ⬜ |
| 107 | While Mikuda works, rest the mouse on Stop for a while | The bar may change its words, but Stop stays under the pointer. Clicking it stops | ⬜ |
| 108 | In a mail page you own, ask Mikuda to write a mail to yourself and send it | A black box "Tab to send" with a ring shows just above Send, never on it, with the amber outline. A real Tab sends, and the page gets no Tab. Try again with Shift+Tab, with Tab held down, and with Tab right after typing: none sends | ⬜ |
| 109 | Ask for something that deletes, such as "press delete" in a file list | The box says "Click here to …"; Tab does nothing but pause. A click on the box confirms; a double click does no more | ⬜ |
| 110 | Ask the brain something it must ask you back | The question shows in a black box beside Mikuda's blue cursor; the bar keeps the title | ⬜ |

## 12: App skills

| # | Run | Look for | Result |
|---|---|---|---|
| 111 | With `app`: Settings > Skills | Figma, Google Sheets and Photoshop are there, all off. Open one: its guide shows. Change a line, Save, close Settings and open it again: the change is kept | ⬜ |
| 112 | In "Your design taste" type your fonts and colours, Save. Then type "my password is x" and Save | The first is kept. The second is refused, and says why | ⬜ |
| 113 | Turn Figma on. With Figma in front and Claude Code: "make a 1080 by 1080 frame with the title Summer sale" | The chat says "Using what I know about Figma." It uses Figma's keys (F, T) more than clicks. Note the time in `task-times.csv` | ⬜ |
| 114 | Any task of 2 or more steps that works, such as "export this frame as PNG" in Figma | The chat asks "Keep them?" with Keep and No. No: nothing in Saved steps. The same again, then Keep: it shows under Figma in Skills. Ask a third time: done "with no brain" | ⬜ |
| 115 | Add an app: name "Blender", program "blender". Then Delete it (two clicks) | It shows, turned on, with a short guide to fill in. Delete needs the second click, then it is gone | ⬜ |
| 116 | Settings > Privacy: private mode on, with a local brain. A task of 2 or more steps that works | No "Keep them?" is asked | ⬜ |

## Voice: speech models and Bangla

| # | Run | Look for | Result |
|---|---|---|---|
| 117 | With `app`: Settings > Voice > Speech to text | Four rows: English, fast (In use), Bangla, Many languages, Cloud: Sarvam. Nothing downloads by itself | ⬜ |
| 118 | Click Download on Bangla (823 MB). Click Stop once, then Download again and let it finish | The percent goes up. Stop leaves no file behind. Done: the row shows Use. Click Use: it shows In use, and the chat notes "Speech to text: Bangla." | ⬜ |
| 119 | With Bangla in use, hold Ctrl+Space and say in Bangla "ক্রোম খোলো" or a sentence to type; with a brain, ask something in Bangla | The words come out in Bangla letters, mostly right. The brain answers in Bangla. Note the seconds a sentence | ⬜ |
| 120 | Wake word on, Bangla in use: "হে মিকুডা" then a request; while it talks, "থামো" | The name is heard; "থামো" stops it | ⬜ |
| 121 | Settings > Brain > Keys: save a Sarvam key. Settings > Voice: Use on Cloud: Sarvam, and speak Bangla | Fewer mistakes than the Bangla model, about 1 s. Then turn private mode on and speak: it says private mode is on, and nothing is sent | ⬜ |
| 122 | Sarvam key saved, private mode off, speaking on: ask in Bangla, with a brain | The Bangla answer is spoken in Bangla (girl: Priya, boy: Shubh). Remove the key: the answer is only shown, never mumbled by the English voice | ⬜ |
| 123 | Add your own model: a .bin from whisper.cpp, then a .safetensors file | The .bin is added and can be used and removed (its file stays). The other is refused, and says why | ⬜ |
| 124 | Bangla model or Sarvam in use, no brain: say "ক্রোম খোলো", then "এটা ছোট করো", then "নোটপ্যাড খোলো" | Each is done at once, with no brain, and the answer is in Bangla ("Google Chrome খুলেছি।") | ⬜ |
| 125 | Say "নিচে স্ক্রল করো", "কপি করো", "নতুন ট্যাব খোলো", "ইউটিউবে বাংলা গান সার্চ করো" | Each is done at once; the search opens YouTube | ⬜ |
| 126 | Say "৫ মিনিটের টাইমার দাও", then "কত সময় বাকি", then "একটা চিঠি লিখে দাও" | The timer is set and told in Bangla; the letter goes to the brain, and nothing is typed by itself | ⬜ |
| 127 | Figma open with a reference picture: "draw a clock like the reference" | The brain plans it from one look; the numbers, ticks and hands go in with few answers (task-times.csv: replies about 3 to 5, all well under the 100.5 s and 23 replies before). Move the Figma window while it works: it stops and looks again | ⬜ |
| 128 | In Figma: "remove the clock", then "undo" | It is removed with no Confirm box, and comes back with undo. In Notepad, Delete still asks | ⬜ |
| 129 | In Figma, with a picture of a dashboard on the canvas: "copy this dashboard" | It measures the picture, makes a frame of a desktop size, puts a colour sheet above it, then pastes the design as SVG in one go. The layers can be changed; colours, lines and text sizes match. Note whether the texts are real text | ⬜ |
| 130 | Same picture: "make a new design based on this" | The same layout, spacing and colours, with other content; as fast as 129 | ⬜ |
| 131 | In Figma: "make all the lines of the clock thicker" | The lines are chosen together with shift+click and changed once | ⬜ |
| 132 | Pinterest open in Chrome: "copy a nice image" | It picks one, copies the picture itself and says so. It does not offer Figma | ⬜ |
| 133 | Then in Figma: "paste it", then "copy the design as it is" | An empty page shows first, beside the picture; then a colour sheet and the parts come in one by one, and the bar says which ("Designing Sidebar"). No long time with nothing new. The parts fit together in their places | ❌ |
| 134 | Figma with a dashboard picture: "copy the design as it is" | The pointer drags the large areas and types the main texts, with their numbers typed on the right; icons, gradients and small texts then come area by area. Everything of the picture is in it, each in its place, and Mikuda never says it is only a rough copy. Note the time, and whether the first box and the first pasted part landed right | ⬜ |
| 135 | Speaking on, English: ask Mikuda to say "I copied the file, verified it and installed the plugin from GitHub" | Every word is said as a word, none letter by letter | ⬜ |
| 136 | Speaking on, English: ask Mikuda to say "Sundar Pichai met Rahim and Nusrat at Ikea, and saved a PDF" | The names are said as words; only PDF is spelled | ⬜ |
| 137 | Open Mikuda. Look at the window in light and dark (Ctrl+K, "theme"). Click each icon on the left, a suggestion, "+" in the message box, then "This chat" | It looks like the user's picture, with nothing cut off. Agents has only Mikuda. A suggestion only fills the box. "+" shows home, "This chat" goes back | ⬜ |
| 138 | In the window press Ctrl+K, type a word of an old task, press Enter. Then Ctrl+K and "voice" | The task opens; then Settings, Voice. Ctrl+K again or Esc closes the search | ⬜ |
| 139 | Download `Mikuda-Setup.exe` from the website on a PC that never had Mikuda, and run it by hand | Windows may warn, as it is not signed. No administrator is asked for. Mikuda is in the Start menu, opens with no black window, and the setup starts | ⬜ |
| 140 | In the setup or Settings > Voice: press Download under "Get the voice". Press Stop in the middle, then Download again. Then quit and open Mikuda | It shows how far it is, goes on, and checks each file. After opening again Mikuda hears and speaks | ⬜ |
| 141 | With Mikuda running and its window closed, open it again from the Start menu | Its window comes back; there is still one Mikuda | ⬜ |
| 142 | Uninstall from Windows Settings: once with No, then install again and uninstall with Yes | With No, settings, history and voice files are still there after installing again. With Yes they are gone | ⬜ |
| 143 | Mac: `mikuda watch` in Terminal (allow Input Monitoring first). Move, click, scroll, type, press Esc | Each shows as `User`, never `Program`; Esc shows as EscDown and EscUp. If it shows `Program`, the takeover check is wrong: stop and report | ⬜ |
| 144 | Mac with a Retina and a normal screen side by side: `mikuda try screen-text`, then `mikuda try` a pointing task on each screen | The pointer lands on the right thing on both screens, also on one left of or above the main one | ⬜ |
| 145 | Mac: a `try` task that clicks, double-clicks, drags and types "héllo 😀" and Command+A | Drags move things, double clicks open, the text comes out exactly, Command+A selects all | ⬜ |
| 146 | Mac: during a `try` task, move the mouse; then press a key; then Esc twice | Mikuda pauses at once each time; Esc twice stops it | ⬜ |
| 147 | Mac: `mikuda start`. Look at the character and bar, over a full-screen app and on another desktop; take a screenshot | They float over everything on every desktop, are not in the screenshot and not in the Dock. Clicks pass through the cursor and outline | ⬜ |
| 148 | Mac: type in Mikuda's text box, paste with Command+V, press Enter; then click another app | The text goes into the box, not the app behind; the app behind stays in front; clicking away leaves the box | ⬜ |
| 149 | Mac: download `Mikuda.dmg` in Chrome and Safari, drag Mikuda to Applications, open it | macOS blocks it once; System Settings, Privacy & Security, Open Anyway opens it. It asks for its permissions, has its icon, and its window opens in Chrome or the browser | ⬜ |
| 150 | Windows: `mikuda start`, record the screen with Clipio, and run a `try` task with a Confirm question | The recording shows the character, bar, cursor and question. `mikuda try sizes` or the app window's live screen shows grey where Mikuda is. Confirm still works, and the task does not wait longer after each step than before | ⬜ |
| 151 | Mac: run the first setup; in "Give access" click Allow at Microphone | macOS asks; after Allow the row says Allowed by itself within 2 s, and Mikuda is in the Microphone list in System Settings | ⬜ |
| 152 | Mac: in the setup's voice step download the file, quit, open again; hold Option+Space, say "open Safari", let go | The head swells while you speak, the right words are in the chat about a second after, and no space is typed in the app in front. The orange microphone sign goes out after you let go | ⬜ |
| 153 | Mac: switch the microphone off for Mikuda in System Settings, hold the talk key; then quit Mikuda and look for `whisper-server` in Activity Monitor | It says it cannot hear the microphone; no `whisper-server` is left | ⬜ |
| 154 | Setup's voice step: press Download under "Get the voice". In the middle switch Wi-Fi off for 10 s, then on again | Both rows show the same percent and it goes up. It goes on by itself from where it was, and ends with "The voice files are here" | ⬜ |
| 155 | Mac: setup, Give access: allow all four rows, open Mikuda again, press Start test, take your hands off, then move the mouse when asked | The pointer goes to two places by itself; at your move it stops and the row says Control is on. A second time, do not move at all: after 20 s it says it did not notice your hand | ⬜ |
| 156 | Mac, Do it: "open Chrome", "open Figma", "open settings", "minimize Figma" with Mikuda's own window open | Each is done at once with no brain. Your own Chrome opens, never a second Mikuda window | ⬜ |
| 157 | Mac, Do it with a brain: "make a new note in Notes that says hello", then "open youtube.com and search for cats" | It finds buttons by their names, pastes with Command+V, and clicks the right things. A button such as Send or Delete asks first | ⬜ |
| 158 | Mac: Settings, Voice. Press Download under "Get the voice", wait, then press "Hear a test" under "Text to speech"; choose Boy and press it again | Before the download "Speak answers" is grey and says what to do. After it Kokoro says Ready with no new start, and a girl's, then a boy's clear voice speaks from the Mac's speakers | ⬜ |
| 159 | Mac, "Speak answers" on: ask for something with a long answer. While it talks hold Option+Space; again, and press Esc twice; again, and switch to headphones in the middle | It is quiet at once the first two times. With headphones it goes on there, or at the next sentence | ⬜ |
| 160 | Windows and Mac: Settings, Dependencies, with no llama.cpp. Press Download at Small | One click brings the engine and the model, with a percent that goes up. Then both say Ready, and the brain has not changed | ⬜ |
| 161 | Windows and Mac: press Use at Small, then ask "what is 2 plus 2" and "what app is in front" | It loads once, answers both, and the second answer is right, so it can see. Nothing needs the internet | ⬜ |
| 162 | Windows and Mac: start a model download and press Stop; start again and switch Wi-Fi off for 10 s | Stop ends it and Download is back. With Wi-Fi back it goes on from where it was | ⬜ |
| 163 | Windows and Mac: press Remove at the model in use, choose another brain, press Remove twice | First it says to choose another brain; then the files are gone from the models folder and Download is back | ⬜ |
| 164 | Windows and Mac: under "Your own model" paste the path of a .gguf, then a path that does not exist | The first becomes the brain; the second says why not | ⬜ |
| 165 | Windows without a graphics card, or on another PC: 160 and 161 | It works on the processor, slower. If Windows says MSVCP140.dll is missing, write it down | ⬜ |
| 166 | Windows and Mac: Settings, Brain, OpenRouter, Connect. Save a key, search a model, press Use, then ask "what app is in front" | The list appears, the test passes, the model is "In use", and the answer is right | ⬜ |
| 167 | Mac: close and open Mikuda after 166 | The key is still there, and the model still works. macOS may ask to allow the Keychain | ⬜ |
| 168 | Windows and Mac: the same with Command Code, once with a Claude model and once with another; and with an own server such as Ollama | Each answers. A wrong key or a server that is off gives a plain reason, and the brain does not change | ⬜ |
| 169 | Mac: open Mikuda from Finder with Codex installed | Codex is found, and the sign-in line works when pasted in Terminal | ⬜ |
| 170 | Windows and Mac: choose a model that cannot see, and ask it to click something; then switch Private on | It says it only answers and does not click; in private mode the service is refused | ⬜ |
| 171 | Mac: select two files and a folder in a Finder window. Say or type "zip these", then "move this to downloads", "rename this to test 2", "delete these", then "undo" | The first time macOS asks to let Mikuda control Finder; after Allow each works, the delete goes to the Trash with Confirm, and undo puts it back where it was. Nothing is replaced | ⬜ |
| 172 | Mac: unzip a zip with odd names (spaces, Bangla, a name that starts with "-"); then one with a name like `../x.txt` | The first comes out whole beside it. The second is refused and nothing lands outside | ⬜ |
| 173 | Mac: Settings, turn "Start with the computer" on, sign out and in; then turn it off and sign out and in | Mikuda starts by itself once, and not after it was turned off. macOS may say a background item was added | ⬜ |
| 174 | Mac: Settings, Voice, Voice ID: learn your voice, then have someone else say a request | Your voice works; the other one is refused. `~/Library/Application Support/Mikuda` has no readable numbers of your voice, and macOS may ask to allow the Keychain | ⬜ |
| 175 | Mac: a Confirm question while TextEdit is in front; press Tab once. Then another question, and press Shift+Tab | Tab alone answers and TextEdit gets no tab. Shift+Tab goes to TextEdit and takes over as any key | ⬜ |
| 176 | Mac: Background, Show the folder, load the add-on in Chrome, then ask for a web task in Background with Chrome closed | Chrome starts with no window, the task runs in Mikuda's own Chrome window, and Esc twice stops it | ⬜ |
| 177 | Mac: Dock on the bottom, then on the left; turn on Reduce motion in Accessibility; run `mikuda app` a second time in Terminal | The character and bar never sit under the Dock or menu bar. With Reduce motion nothing slides. The second start brings the first window to the front | ⬜ |

## N9: Linux

On a computer with Linux. Run `mikuda` from a terminal. "X11" means the login screen's "Ubuntu on Xorg" (or another X11 desktop); Ubuntu's usual login is Wayland.

| # | Run | Look for | Result |
|---|---|---|---|
| 178 | Automatic, on a pretend X11 screen (Xvfb, also in GitHub's checks): `DISPLAY=:99 MIKUDA_XVFB=:99 cargo test pretend_screen -- --ignored` | The screen and picture are right; Mikuda's moves and keys are not taken for a hand; a Bangla letter is typed through a lent key, which is given back; xdotool's input counts as a program, never the user; it still may not act | ✅ |
| 179 | X11: `mikuda doctor` | The monitors with their right scaling, and "Picture: Seen" | ⬜ |
| 180 | X11: `mikuda app`, then the control test in the setup | The pointer moves, your hand stops it, and then `mikuda` says it can see and control the screen | ⬜ |
| 181 | X11, after 180: ask for a task; move the mouse during it; then another task and press Esc twice; then one while `xdotool mousemove 10 10` runs in another terminal | The mouse pauses it, Esc twice stops it, xdotool's move does not pause it | ⬜ |
| 182 | X11, after 180: ask Mikuda to type "হ্যালো, Mikuda" into a text editor | Every letter is right, and the keyboard types as before afterwards | ⬜ |
| 183 | X11 with two screens: `mikuda doctor`, then a task on the second screen | Both screens found; clicks land on the right place on both | ⬜ |
| 184 | Ubuntu's usual Wayland login: `mikuda` and `mikuda doctor` | It says Linux (Wayland), cannot see or control the screen, and explains how to choose X11. Nothing moves. Tried in WSL on 2026-12-20: right, but WSL is not a full desktop | ⬜ |

## Voice: tap to talk and the microphone

| # | Run | Look for | Result |
|---|---|---|---|
| 185 | Windows and Mac: tap the talk key once, wait 2 s, say "open calculator", then be quiet | It keeps listening after the tap, and the calculator opens about a second after you stop. The microphone sign goes away | ⬜ |
| 186 | Tap, say nothing for 6 s; then tap, speak, and tap again in the middle; then tap, speak, and press Esc twice; then click the microphone button once and speak | Nothing said: it says it heard nothing. The second tap ends it at once with what was said. Esc twice throws it away. The button works like a tap. Holding the key still works as before | ⬜ |
| 187 | Windows with two microphones (a USB one or a headset): Settings, Voice, choose the second; tap the talk key and speak into it; unplug it and speak into the first; choose "The usual one" | `mikuda doctor` lists both. The chosen one hears you; unplugged, the usual one does. The microphone sign shows only while listening | ⬜ |

## Repeat mode

| # | Run | Look for | Result |
|---|---|---|---|
| 188 | Open a long web page or Instagram Reels in Chrome. Say or type "scroll down every 5 seconds 4 times"; for Reels "press down every 15 to 20 seconds", and say "hey mikuda look at the reel and set timer for scroll every after 10s" | It scrolls (or goes to the next reel) on its own, with no brain, and the bar shows "Repeating: … · 2 done" with Stop. It ends with "Done: …, 4 times" | ⬜ |
| 189 | During a repeat, move the mouse; then type "continue"; then during it press Esc twice, and type "continue" again | The mouse pauses it and it says "Paused after N. Say or type "continue" to go on"; continue goes on counting from N; after Esc twice, "continue" is not a command any more | ⬜ |
| 190 | During a repeat, click another app; then try "press enter every 10 seconds" and "scroll down every second" | It stops and says the first app is not in front any more. Enter is refused before anything happens; every second is refused as too often | ⬜ |
| 191 | In Figma or Canva, ask the brain to delete a shape with the Delete button or the right-click menu; then ask it to "delete my account" or "empty the trash" | The shape goes with no question, and Ctrl+Z brings it back. The account and the trash still show Confirm | ⬜ |
| 192 | In File Explorer, select 3 files on drive C: and say "delete these"; then "undo"; then select 21 files, and then 1 file on a USB stick, and say "delete these" | The 3 go to the Recycle Bin with no question and Mikuda says "undo" brings them back; undo does. 21 files and the USB file show Confirm | ⬜ |
| 193 | Settings > Privacy > Watch mode: turn it on. Open a .txt or .docx file from File Explorer and work in it for 20 s; open a YouTube video in Chrome for 20 s; open VS Code. Look at the list in Settings | Each shows in the list with its time: the file with its path, the video with its address, VS Code as an app. Nothing shows while it was off | ⬜ |
| 194 | Open a Chrome Incognito or Edge InPrivate window, a sign-in page and a bank page; turn on private mode and open another file | None of them shows in the Watch mode list | ⬜ |
| 195 | With Watch mode on and a file noted, close it, restart the PC, start Mikuda, and say "open my last project"; then "open the last video"; then "where was I" | The file opens with no brain, "Opened plan.txt."; the video opens in the browser; "where was I" opens the newest thing that was not only a glance | ⬜ |
| 196 | Remove one line in the Watch mode list, then Clear all; then note something again and say "forget everything" | The line goes; Clear all empties the list; after "forget everything" the list is empty and watch.jsonl is gone from Mikuda's folder | ⬜ |
| 197 | Start Mikuda and wait a minute. Say or type "find my cv" (or a file you have), "where is the file budget", "find photos of cat", "find my last photo", "where is the folder Mikuda" | Each answers in about a second with no brain: "Found … in …. Also: …", and File Explorer opens with the file selected. Nothing is opened or deleted | ⬜ |
| 198 | After 197, say "open it"; find another file and say "delete it", then "undo" | The shown file opens; the other goes to the Recycle Bin and comes back with undo, as for any selected file | ⬜ |
| 199 | Say "search for cats", "find cats" and "where is the mouse" | "search for cats" is a web search; the other two are not file searches (they go to the brain) | ⬜ |
| 200 | With a Gemini key saved, open a 10 minute YouTube video in Chrome and say "summarize this video" (also try a Short and "what is this video about") | The bar says "Gemini is watching the video…" and the summary comes in about 30 s or less, shown and spoken: one main point and a few short points. Note the time | ⬜ |
| 201 | Say "summarize this video" with Google's front page, a YouTube search page, private mode on, and with no Gemini key | Each says why at once and sends nothing | ⬜ |
| 202 | Say "summarize this video" on a long video, then press Esc twice | It stops at once and says so | ⬜ |
| 203 | Settings > Dependencies > Video summary: press "Get it" | It downloads about 24 MB with a count, then says Ready. "Get it again" and "Delete" work | ⬜ |
| 204 | Remove the Gemini key for a moment (or turn on private mode with the local model as brain). Open a YouTube video with captions and say "summarize this video" | The bar says "Reading the video's transcript…" then "Summing it up…"; the summary comes from your brain. History names "(transcript)". Note the time | ⬜ |
| 205 | Same, on an Instagram or Facebook reel, or a YouTube video with no captions | "No transcript. Getting the video's sound…", "Turning the sound into words… 1 of N", then the summary. History names "(sound)". Note the time for a 10 minute video | ⬜ |
| 206 | During 205, press Esc twice | It stops at once, and no yt-dlp or Whisper is left running in Task Manager; Mikuda's folder has no "video-" folder left | ⬜ |
| 207 | With a cloud brain, open YouTube Shorts or Instagram Reels in Chrome and say "like this and go to the next one every 15 seconds 4 times" | The brain does it once. Then the bar shows "Repeating: like this and go to the next one every 15 seconds · 1 done", and it goes on with no brain (History shows no brain time for the later rounds). It ends with "Done: …, 4 times". The chat offers to keep the steps | ⬜ |
| 208 | Click Keep after 207, then say the same again | It says it uses the steps that worked before, and the brain is not asked at all, not even for the first round | ⬜ |
| 209 | During 207, move the mouse and then type "continue"; then on a page where the button is gone (close the tab, open another site in the same app) let a round run | It pauses and goes on as in 189. When the button is gone it stops and says the steps did not work this time, and after how many | ⬜ |
| 210 | Say "write hello in the search box every 10 seconds" and "summarize every email" | The first: the brain may do it once, then Mikuda says it needed typing and repeats nothing. The second is a normal brain request, not a repeat | ⬜ |
| 211 | Settings > Brain > Connect any other AI > Google Gemini (with the Gemini key saved): choose a model and Use; also run `mikuda brain gemini` | Its list has Gemini models only (no embedding, speech or live ones); the picture test passes and it is chosen. Test tasks 1 to 3 work with it | ⬜ |
| 212 | With the Claude API or Gemini as brain, run a task of 5 or more steps, then another within a minute. Look at Settings > Task times | The second and later steps start sooner than before this change (no new connection each time). Note the times | ⬜ |
| 213 | Phase 7 measure: run test tasks 1 to 12 with Claude Code, Codex, the Claude API, Gemini, and the Small local model | Task times has a line for each brain and task: time, result. This table closes phase 7 and F1 | ⬜ |
| 214 | With the wake word on, ask "Hey Mikuda, what time is it?"; while it answers, start a YouTube video with speech; after the answer, say "and what day is it?" without the name | The follow-up is not taken: the bar says "Sound is playing, so say "Mikuda" first." Then "Mikuda, what day is it?" works. The video's own words never start anything | ⬜ |
| 215 | Same as 214 with the video paused: say the follow-up without the name | It works without the name, as before | ⬜ |
| 216 | With a brain and a speech model ready, play an Instagram reel (in the browser, signed in) or a video in a desktop app such as VLC, and say "what is this reel saying" | The bar shows "Listening to the video… N s"; it stops about 3 s after the clip ends (or at 2 minutes for a reel that loops); then "Turning the sound into words…", and a short summary is shown and spoken. History names "(PC sound)". The microphone is not used for it | ⬜ |
| 217 | Say "what is this video saying" with nothing playing; and once more, pressing Stop while it listens | "I heard nothing playing. Play the video, then ask again." after about 10 s; Stop ends it at once | ⬜ |
| 218 | The first time 216 runs with a cloud brain | The chat says once that the words heard go to that brain, and the sound stays on this PC. Not again the next time | ⬜ |
| 219 | Start a harder repeat from saved steps (208), then change the page so the clicked button gets another name (or open another reel site in the same browser) | The chat says "Asking the brain to look again"; the brain does it once, the repeat goes on and counts on, and new steps are offered to Keep. After 3 such times it stops and says so | ⬜ |
| 220 | Play an Instagram reel that loops, say "what is this reel saying", wait 20 s, then say "Mikuda, stop" | The hearing ends at once and a summary of what was heard comes. Then try the Stop button during the hearing: it ends everything with no summary | ⬜ |

## Fun faces

| # | Run | Look for | Result |
|---|---|---|---|
| 221 | With Mikuda idle, play a song on YouTube or Spotify for 10 s; keep it playing for 2 minutes; then pause it | After about 4 s headphones go on, the eyes close and the head nods, notes float up, and the bar says "Vibing to your song 🎶" once. After 1 minute it dances with the headphones on for about 15 s each minute. About 8 s after the pause the headphones come off. Mikuda's own spoken answers never put them on | ⬜ |
| 222 | Say or type "Mikuda, dance"; then "be cool"; then "thank you" | "Let's dance! 💃" and it swings side to side for about 12 s; "Feeling cool 😎" with sunglasses for about 30 s; "You're welcome! 😊" with smiling eyes and pink cheeks. No brain is used (History shows no brain time); nothing is clicked or typed | ⬜ partly on Mac: the words, by voice; the face not looked at |
| 223 | Say "নাচো" and "ধন্যবাদ" | The same as "dance" and "thank you" | ⬜ |
| 224 | Leave Mikuda unused for 10 minutes, with no song playing; then move the mouse over it | It gets sleepy: eyes nearly shut, Z's float up, and the bar says "Zzz… call me when you need me". With the mouse over it, it wakes at once | ⬜ |
| 225 | During a fun face, ask for real work ("open calculator"); and during the song of 221 | The fun face goes away at once and the usual moods show (listening, thinking, working, done). After the work, it is happy for about 5 s, then the song's headphones come back | ⬜ |
| 226 | Open the app window during 221 and 222 | The small faces in the window show the same fun face | ⬜ |

## Notch and floating

| # | Run | Look for | Result |
|---|---|---|---|
| 227 | Settings, General, Style: choose Notch; then Floating. Then say "notch mode" and "floating mode" | Within 2 s the cloud goes and a small dark bar with a tiny Mikuda hangs from the top middle of the main screen; Floating brings the cloud back where it was. The words do the same, with no click | ⬜ |
| 228 | In notch style, ask for work ("open calculator"), then press Stop in the notch during it; and ask something that needs Confirm | The notch widens with the title and Stop at the right; Stop stops at once. The question shows beside what will be clicked, as before, and Confirm needs a real click | ⬜ |
| 229 | In notch style: click the face, type a request and press Enter; double click the face; try to drag it | Typing happens in the notch; the double click opens the quick panel; it never moves | ⬜ |
| 230 | First start with no saved place (delete `place` from the settings file), floating style; at 100 %, 150 % and with two monitors in notch style | The cloud starts at the top middle and can be dragged anywhere. The notch is on the main monitor, in the middle, inside the screen, at every scaling. Note whether it covers browser tabs | ⬜ |
| 231 | Floating style: play a song in Spotify, or a song on YouTube in Chrome or Edge, and wait 5 s | Mikuda dances with headphones, happy eyes and notes; under him a bar with the song's cover in a circle, its name and moving bars. A new song changes the cover and name within about 2 s | ⬜ |
| 232 | Notch style during 231; then ask for work ("open calculator") | The notch shows the small dancing face, the cover, the name and the bars. Work replaces it at once with the title and Stop; after the work the song comes back | ⬜ |
| 233 | Run `cargo test real_song -- --ignored --nocapture` with a song playing; then pause the song for 10 s | It prints the song, the artist and the cover's size. When paused, the bars stop moving and after about 8 s of quiet the song and headphones go | ⬜ |
| 234 | During 231 (floating) and 232 (notch), put the mouse on the song's bar | It opens into a player: cover, name, artist, the time going on, back, pause, next. Away from it, it closes again | ⬜ |
| 235 | In the player press pause, then play, then next, then back | The song pauses and plays, goes to the next and back, in Spotify and on YouTube; the button and the name follow within a second | ⬜ |
| 236 | Notch style: say "set a timer for 2 minutes" and "remind me in 10 minutes to call mom" | Two lines hang under the notch: "Timer 1:59" and "call mom 9:59", counting down each second, the soonest on top. When the 2 minutes end, it rings as before and its line goes | ⬜ partly on Mac: the timer only, by voice |
| 237 | Press ✕ on the "call mom" line | Only that reminder is gone; it never rings | ⬜ |
| 238 | Ask something with a long answer ("tell me about the moon"), then put the mouse on the answer, in both styles | The bar grows down and shows the whole answer; it stays while the mouse is on it, and goes a few seconds after the mouse leaves | ⬜ |
| 239 | Notch style: click the answer's words, then click the small face | The words open the quick panel; the face starts typing | ⬜ |
| 240 | Notch style: ask something short | The answer slides down out of the notch. With Windows animations off it just appears | ⬜ |
| 241 | Notch style, "Hide in full screen" on: play a YouTube video full screen (F11 or the full screen button), then ask Mikuda something by its key | The notch is gone while the video fills the screen; it comes back to show the answer, and goes again when quiet. Leaving full screen brings it back | ⬜ |
| 242 | With two screens: Settings, General, Notch screen, Mouse; move the mouse to the other screen | Within 2 seconds the notch moves to the top of that screen. "Main" keeps it on the main screen | ⬜ |

### The Mac does what Windows does (2026-12-20)

Do 149, 151 and 155 first: Mikuda must open, have its permissions, and pass the control test.

| # | Do | Right when | Result |
|---|---|---|---|
| 243 | Mac with two microphones (headphones with one): Settings, Voice, choose the second; speak; take it away and speak; choose "The usual one" | The chosen one hears you; without it the usual one does | ⬜ |
| 244 | Mac: play a song in Music for 15 s. Put the mouse on the bar and press pause, then Allow when macOS asks; then play, next, back | Headphones and dancing. Before Allow the bar says only "Music", and macOS asks nothing before your click. After it: cover, name, artist, time, and the buttons work | ⬜ |
| 245 | Mac: the same with a song on YouTube in a browser | Headphones, dancing and the video's name while its tab shows; no cover, and no player opens under the mouse | ⬜ |
| 246 | Mac: 214 and 215 (a follow-up while a video plays, and while it is paused) | As there. Note how long after the pause the name is still needed | ⬜ |
| 247 | Mac: 216, 217 and 220 (what is this reel saying). Run `cargo test real_mac_can_be_heard -- --ignored --nocapture` with a video playing first | About 50 pieces a second and "loudest" above 0; then as in those tests. Mikuda's own voice is never heard | ⬜ |
| 248 | Mac: 193 and 195 with a TextEdit or Pages file, and a PDF in Preview | The file shows with its path, and "open my last project" opens it | ⬜ |
| 249 | Mac: 197 and 198 (find files, open, delete, undo) | As there, with Finder and the Trash. macOS may ask to allow Desktop, Documents and Downloads | ⬜ |
| 250 | Mac: 203 to 206 (get yt-dlp, transcript, sound, Esc twice) | As there. macOS lets yt-dlp run with no warning, and nothing is left in Activity Monitor | ⬜ |
| 251 | MacBook with a real notch: 227 to 229, 234 and 238 in notch style | Nothing hides behind the notch: the face left, words and Stop right, big things below it. Buttons never move from under the mouse | ⬜ |
| 252 | `mikuda skill add ../mikuda-skills/photoshop-expert`, Settings, Skills: turn on Photoshop Expert, press Test, with a document of your own open in Photoshop | Photoshop comes in front for a few seconds, then your window is back. "Everything works: 25 commands". Your document is untouched, and the test's own is closed | ⬜ |
| 253 | Add a logo and a photo on the card, by the button and by dropping | Both are in the list. A text file is refused | ⬜ |
| 254 | Write your brand colours and font in Your design taste. Show a banner, say "make one like this", with your words | Mikuda looks once, then builds layers in your colours with your logo; the bar says "Photoshop", the step and Stop. Your mouse does not move. It ends with "The design is ready" and what is weak | ⬜ |
| 255 | While it builds: type in another app; then click in Photoshop; then say "go on" | Goes on while you type elsewhere; pauses at the click and Photoshop is yours; goes on in the same document without making anything twice | ⬜ |
| 256 | While it builds: press Stop; again with Esc twice; again by saying "stop"; again during a background removal | It stops after the step that is running, nothing more is made, and Photoshop is free | ⬜ |
| 257 | Ask for something no command can do, such as a filter from the menu | The bar says "Design ready. I'll use the mouse now" for 3 seconds, then Mikuda does it like a human. Moving your mouse pauses it | ⬜ |
| 258 | After 254 say "make the title bigger"; then do 252 and 254 on Windows and with Photoshop 2025 | The same document changes. The others as there | ⬜ |
| 259 | Mac: Settings, Skills, Photoshop Expert: turn on "Press Yes for me", then Test | Photoshop asks "You are about to load a JavaScript file", and Mikuda presses Yes within a second or two. Your mouse does not move. The chat says "Pressed Yes in Photoshop, for my own script" | ⬜ |
| 260 | Turn it off, press Test, and wait 20 seconds before you click Yes; again, and click No | The bar says "Photoshop asks about my script. Click Yes", no second question comes, and it starts after your Yes. After No it says that nothing was made | ⬜ |
| 261 | With it on, open a script of your own in Photoshop (File, Scripts, Browse) and leave the question open; then press Test | Mikuda presses nothing, opens nothing, and says that Photoshop already asks | ⬜ |
| 262 | Open Agents. Turn Photoshop Expert off and on in Settings, Skills. Then ask for a design, and after it something simple | The designer joins and leaves the list. While it works, its triangle is on the flower (floating, notch, window) and the top says its name; its answer has its name. Then Mikuda is back | ⬜ |
| 263 | With no Photoshop Expert: Settings, Skills, press Get, then Turn on. Then delete it, turn the internet off, and press Get | It is there in a few seconds, off until you turn it on; then the designer joins Agents and the card shows Test. With no internet it says so, and Try again works | ⬜ |
| 264 | (Needs the skill pushed and pinned; not possible yet) With an older Photoshop Expert on: the card shows "A newer Photoshop Expert", press Update | It is still on, with the same taste and pictures, and Test passes | ⬜ |
| 265 | Show a dark poster with a person, glass boxes, glow and small text, and say "copy it exactly" with your photo; then another and say "make one like this" | Copy: every element is there (also small text such as "17 DAYS" and logos), in place; no white edge round the person; the glass shows the blurred picture behind. Like this: its own layout in the same mood. Neither draws a stand-in person | ⬜ |
| 266 | In Chrome on Pinterest, say "copy the first picture" | Mikuda opens that picture's own page and copies the large picture, not the small one on the board | ⬜ |
| 267 | Play a YouTube video, then a song in Spotify or Music, for 15 s each. Then a sound with neither: a call, a game, a muted page, a system sound | Headphones after about 10 s for YouTube and the song. Never for the others | ✅ |
| 268 | Photoshop Expert on, Press Yes for me on: press Test and keep your hands off Photoshop | The bar shows each step ("Cutting out the photo", "Making the glass box" …). In 1 to 3 minutes the line under Test says "Everything works: 31 commands. Your banner is open in Photoshop", and the chat says it too | ✅ |
| 269 | Look at the banner in Photoshop | Dark poster, the maker's photo cut out with no white edge, Mikuda's own icon large behind him with a soft blue glow and its face above his head, "MIKUDA" and "VOICE ASSISTANT" at the top, the line about what Mikuda does, "Meet Mikuda." in an italic serif fading grey to white, a glass card with the small icon, and at the foot the small photo, "Ferdous Mikdad · Maker", "ferdousmikdad.com". No hard dark band. Every part in its own named group. Nothing was saved | ⬜ |
| 270 | Leave Mikuda alone for a minute, then say or type a request that looks at the screen | It answers as before; the first look is a little quicker (measured: 162 ms cold, about 40 ms ready) | ⬜ |
| 271 | Mac: Mikuda's icon is in the Dock. Click it; minimise the app window and click it again; type in Mikuda's own text box; press Cmd+Tab to Mikuda | The app window comes to the front each time from the Dock, never a second window and never "Not here.". Typing in the text box is not interrupted. Cmd+Tab only switches | ✅ |
| 272 | Fresh install: let the voice files download, then press Restart now on Settings, Voice | Mikuda closes and opens again by itself; Wake word and Speak answers can be turned on. The microphone list says "set in System Settings" on a Mac | ⬜ |
| 273 | Photoshop Expert on, Photoshop open, no picture shown: say "design a hiring banner in Photoshop" | The bar says "Looking for ideas on Dribbble" for up to a minute, no browser window opens, then Pixie makes its own design in that mood (not a copy of one) | ⬜ |
| 274 | Same as 273, but press Stop while it says "Looking for ideas" | It stops at once; nothing is left open | ⬜ |
| 275 | Turn private mode on, then ask for a design with no picture | No looking for ideas; it designs from its own guide | ⬜ |
| 276 | In Preview or Photoshop, say "watch me export as PNG" (or Settings, Skills, Watch me). Open the menu, click Export, close the box with Esc, then say "done" | The bar says "Watching you" with Stop. After "done" the chat lists each step by its name, with Keep and No. Nothing is saved before Keep | ⬜ |
| 277 | After Keep, say "export as PNG" in the same app | It does the same steps with no brain. Settings, Skills shows "worked 1 time" | ⬜ |
| 278 | "Watch me write a note", type some words, "done" | It says it can't save it, as you typed text, and never shows the words | ⬜ |
| 279 | "Watch me test", then press Stop; again, with Esc twice; again, and wait 5 minutes | Stop and Esc twice: "Nothing of it was kept". After 5 minutes it stops by itself and says so | ⬜ |
| 280 | With an app in front (Photoshop, Blender, Notes), say "learn this app". Read the list in Settings, Skills, then Keep | A few seconds; no menu opens and nothing is clicked. The list has real commands with their right shortcuts, and no recent files, pages or window names | ⬜ |
| 281 | After 280 ask for something in that app that has a shortcut, such as "group these layers" | It uses the shortcut at once. Windows: only the buttons that showed are known | ⬜ |
| 282 | Keep steps for a job, then change the app so one name is gone (another language, or a renamed layer), and ask again | "The saved steps did not work this time", the brain finishes it, and the chat offers the fixed steps. After Keep they work with no brain | ⬜ |
| 283 | Mac: Orca full screen, Chrome on another desktop. In Orca say "go to Chrome", wait, then "go back to my screen" | The screen slides to Chrome and stays there until you say it. Then "Back in Orca." | ⬜ |
| 284 | In Orca full screen say "next screen", then "previous screen"; then "next screen" on the last one | It slides like a swipe and says which app is there. On the last one: "The screen did not change" with the reason | ⬜ |
| 285 | In Orca say "open youtube.com in Chrome, search for cats and come back to this screen" | It does it in Chrome, then comes back to Orca by itself, and only then says it is done | ⬜ |
| 286 | Two tasks one after the other in two other apps, then "go back to my screen". Again, but swipe to a third app yourself between them | First: back in Orca. Second: back in the app you swiped to | ⬜ |
| 287 | Ask for 285 and press Stop, or move the mouse, while it works in Chrome | It stops or pauses there and does not go back by itself | ⬜ |
| 288 | One app with two windows on two screens (two Chrome windows): "what is open?", then ask for the page in the other one | The right window comes, not the nearest one | ⬜ |
| 289 | Windows: two desktops, "next desktop" and "previous desktop" | It changes. Windows on other desktops are not listed yet | ⬜ |
| 290 | Windows: click the Desktop, then click Mikuda's own window, and ask "open Notepad"; again with a brain: "open Chrome and find YouTube". Then on the Desktop ask it to type hello | Both open. Typing is refused until a window is in front | ⬜ |
| 291 | Settings, Brain, Codex: put in a model ID and "High", save, and ask something. Then a wrong ID. Then empty | The first answers; the wrong one says the model is not supported; empty works as before | ⬜ |
| 292 | Settings, Voice: get "English, better recognition" and choose it. Say a few long sentences | It downloads 190 MB and hears at least as well as the fast one; note how long it takes | ⬜ |
| 293 | Say "open You Tube" and "open G mail" | They open at once, with no brain | ⬜ |
| 294 | Hold the talk key: "Open YouTube", wait a second, "no, open Gmail", let go | Nothing opens before you let go, and the whole sentence counts | ⬜ |
| 295 | Gemini Live: a task with several clicks | It works from the newest screen after each click | ⬜ |
| 296 | `mikuda try sight <folder>` with two windows side by side, then look at the pictures in the folder | `window-1.jpg` shows only the window in front, all else grey; `everything-1.jpg` shows both | ⬜ |
| 297 | The same with a window lying partly over the front one, and in a full-screen app | The part under the other window is grey; the full-screen app shows whole | ⬜ |
| 298 | Open a menu, a right-click menu and a save box, and ask Mikuda to choose something in it | It sees and uses them | ⬜ |
| 299 | Put a password manager, a private browser window and your bank's page in front, one after the other, and ask "what do you see?" | Each time it says the window is private and tells nothing of it. It types and clicks nothing there | ⬜ |
| 300 | Settings, Privacy: add a word from a window's title, save, and ask again with that window in front | It is private now | ⬜ |
| 301 | Ask for a job with several clicks in a browser, and note the time | It works as well as before, and is not slower | ⬜ |
| 302 | "Compare these two windows, you may see everything" | It asks with Confirm. After your click it sees both; the next request sees only the front one again | ⬜ |
| 303 | A task with Gemini Live, one in Background, and one from another assistant | Each sees only its own window | ⬜ |
| 304 | Settings, Privacy, What the AI saw: Show it | The last picture, the same as was sent; after a private window it is not that window | ⬜ |
| 305 | Ask for a job with several clicks in an app you know | Each click does what it says; the bar never says done when nothing happened | ⬜ |
| 306 | Ask Mikuda to click something that does nothing, such as a greyed button | It says that nothing changed, does not click it again and again, and tells you plainly | ⬜ |
| 307 | Ask it to read very small text, or to click a very small icon | It looks closer at that part, and reads or hits it | ⬜ |
| 308 | `mikuda try speed` with a normal window in front | A short list of where the time goes; nothing is clicked or typed | ⬜ |
| 309 | Do one task with a brain and one with no brain, then look at the chat and History | Each shows its time; the first shows the AI's use, the second "no AI" | ⬜ |
| 310 | The same with Codex and with Gemini Live | The use is shown, or "not counted" | ⬜ |
| 311 | Say "remember that my brand colour is #FF5A36", then ask what it remembers, then for a design, then "forget my brand colour" | It is in Settings, Skills, Your design taste; the design uses it; then it is gone | ⬜ partly on Mac: with a fact of its own, not a design |
| 312 | In Figma: "make a frame 1080 by 1350", click Keep, then "make a frame 800 by 600" | The second is done with no brain, in the right size | ⬜ |
| 313 | After 312 say "make a frame 800 by 600 in red" | It goes to the brain; the frame is red | ⬜ |
| 314 | Open saved-steps.json after 312 | It has `{1 number}` and `{2 number}`, and nothing you typed | ⬜ |
| 315 | Settings, Skills: open a skill, "Make a file", read it, then "Choose a file" with it, and Add | It is shown whole before Add, comes beside the first one, and is off. After turning it on its steps work; Delete takes them away | ⬜ |
| 316 | Settings, Skills: Get Photoshop Expert, or Update an older one | Version 0.3.0 is there, and its Test passes | ⬜ |
| 317 | Windows: "learn this app" in Notepad++ or another app with a menu bar; again, and press Stop in the middle | Each menu opens and closes by itself, nothing in it is chosen, and the list has the commands with their keys. Stop ends it and no menu stays open | ⬜ |
| 318 | With the voice on, in an app you know: "how do I …?" | It points at each thing and says one sentence for it; the next comes after it was said. Nothing is clicked | ⬜ |
| 319 | After 318 say "let me try" | It waits at each step until you did it; a click somewhere else pauses | ⬜ |
| 320 | After 318 click "Now do it" on the bar; then ask something else in Show only | It does exactly that, once; the next request only shows again | ⬜ |
| 321 | After a lesson say "now do it" | It asks for a click first | ⬜ |
| 322 | "Show me the names", then "press" and a name or number; also in a browser with a full page | Readable tags that cover nothing important; the right thing is pressed; they go when you click or scroll | ⬜ |
| 323 | "Every day at (in 3 minutes), open example.com and tell me what it says", click Confirm, and take your hands off | The question names what, when, where and which AI. It runs by itself, and tells you | ⬜ |
| 324 | The same in Bangla: "প্রতিদিন সকাল ১০টায় …" | It understands the day and the time | ⬜ |
| 325 | Keep using the mouse at the time of the job, then rest | It waits until your hands rest, then begins | ⬜ |
| 326 | A daily job that would send something | It does the rest and says that this waits for your click. Nothing is sent | ⬜ |
| 327 | Close Mikuda over the time of a job, and open it the next day | My day says it was missed. It is not done late | ⬜ |
| 328 | "Add: finish the banner by Friday", "what is my plan today?", "move it to tomorrow", "done with the banner" | It says each thing back right, and My day shows the same | ⬜ partly on Mac: by voice; "move it to Friday" on a Friday said today, fixed after |
| 329 | Ask for a design, then "no, make it green", and the same another day | The Book of You has a suggested line about green, not used yet. After Keep the next design uses it | ⬜ |
| 330 | When it asks why, say "because …"; another time "don't learn from this one" | The reason is in the suggestion; the other one is gone | ⬜ |
| 331 | Settings, Book of You: pick ten times in "This or this?" | The cards are clearly different, it says whether it guessed, and suggests lines | ⬜ |
| 332 | When a kind is ready, let it go one step up, and ask for a design | It does as the step says. After you change it, the step goes down | ⬜ |
| 333 | My day: turn on Morning plan and Evening report, and use the computer the next morning and after 18:00 | Each is said once, short and right, and not while you work with Mikuda | ⬜ |
| 334 | Stop a task in the middle, then say "go on with …" and a word of it; stop another and click Forget it | It goes on with the first; the other is gone | ⬜ |
| 335 | "What is waiting for me?" after a daily job left a risky step | It is in the list, also in My day | ⬜ partly on Mac: with nothing waiting |
| 336 | Turn on Remember with the AI, and say "finish that thing from yesterday" | It finds the right one, or asks which one | ⬜ |
| 337 | Settings, General, Language: বাংলা. Use the bar and every page | Buttons, titles and states are in Bangla, fit, and read well | ⬜ partly on Mac: pictures of the pages only |
| 338 | Ask in Bangla: "আজ আমার কী কাজ" | The answer is in Bangla, and your own words are as you said them | ⬜ |
| 339 | On a Mac without a Sarvam key, ask something in Bangla | The Mac says the answer in Bangla | ⬜ |
| 340 | Type your name in Settings; change way-of-speaking.md | Mikuda uses the name now and then, and speaks as the file says | ⬜ |
| 341 | Set a reminder for one minute, and play a film in full screen | It is shown, and not said out loud | ⬜ |
| 342 | Say "make a helper" and answer its questions | One question at the end shows the name, the job and the list; after your click it is in Agents | ⬜ |
| 343 | Say "make a helper" and then "stop" | Nothing is made | ✅ Mac |
| 344 | Give a helper a job on a site that is not on its list | It says the site is not on its list. Nothing there is read | ⬜ |
| 345 | Take a site off its list in "List and notes", and ask again | It no longer goes there | ⬜ |
| 346 | Give two helpers web work at once; press Stop in the middle | Two windows work side by side; both end at once | ⬜ |
| 347 | Ask one helper for something another one does | It hands it on, and both chats say so | ⬜ |
| 348 | Put two helpers in one folder and ask "All in" that folder | Both answer, each in its part | ⬜ |
| 349 | Say "make a branch" and choose shop | Five questions, one click, then a book, a manager and two workers | ⬜ |
| 350 | Ask the manager for a small job | It gives it to a worker, checks it against the book, and reports | ⬜ |
| 351 | "Every Monday at 9, [branch], write the plan for the week" | A question first; on Monday the report is in its chat, and a risky step waits for you | ⬜ |
| 352 | Set the limit of a branch to 1 and ask twice | The second time it says the limit is reached | ⬜ |
| 353 | With two branches, ask one about the other | It does not know it | ⬜ |
| 354 | Settings, Privacy, Check my history. Then change one word in history.jsonl while Mikuda is closed, and check again | First all lines are right; then it names the line that was changed | ⬜ partly on Mac: the first half |
| 355 | Open a task that used a brain in History | "Sent to an AI" says words, how many pictures, and to whom | ⬜ |
| 356 | "Find out which laptop is best for Blender under 1000 dollars" | A short answer aloud, and a card where each claim has a page and its words, or is marked as a guess | ⬜ |
| 357 | Open two sources of the card and look for the words | They are there | ⬜ |
| 358 | Click Keep it | The chat says where the file is, and it opens | ⬜ |
| 359 | Settings, Skills, Figma: Show the folder. Import it in Figma's desktop app and run it | The plugin and Settings both say connected | ⬜ |
| 360 | Select a frame and say "change the title to Welcome" | A copy beside it has the new title; your frame is as it was; your mouse stays free | ⬜ |
| 361 | With nothing selected: "make a login screen in Figma" | A new frame with a login screen | ⬜ |
| 362 | Say stop in the middle of a big design | It stops; what was done is only in the copy | ⬜ |
| 363 | Setup, step 1: See it work | A drawing writes a mail and asks before it sends; your mouse does not move | ⬜ |
| 364 | With no voice files: get them in the setup and wait | Mikuda says it can hear you, with no restart; the talk key works | ⬜ |
| 365 | Setup, last step: tap the talk key and say "what time is it" | The words it heard, and the answer | ⬜ |
| 366 | With a newer release on GitHub: start Mikuda, wait | It tells you once; Settings, About shows Get it, then Install; Install closes Mikuda and opens the installer | ⬜ |
| 367 | The same with the switch off, then in private mode | It does not ask and does not tell | ⬜ |
| 368 | Click Install while Mikuda works | It refuses until the work is done | ⬜ |
| 369 | Settings, Brain: Let it watch, on. Say "figma ta kholo" | Figma opens as before; after some seconds a note says what the small brain would have done | ⬜ |
| 370 | Mark a note Right, another Wrong, click Right again | The count changes; the last click is taken back | ⬜ |
| 371 | Private mode on, or a private window in front: ask something | No note | ⬜ |
| 372 | Click Save for training, then Clear | A file with only the marked notes is shown in its folder; after Clear both files are gone | ⬜ |
| 373 | Use it for a day | Mikuda is not slower than before; no request goes another way because of the small brain | ⬜ |
| 374 | Settings by voice, each: "floating widget", "make yourself in the notch", "guide mode on", "light mode", "Bangla mode on", "English mode" | Each changes at once and Mikuda says so | ⬜ partly on Mac: not "guide mode" |
| 375 | "Mikuda, private mode off", "use Claude Code", "do it mode" | Nothing changes; the right place opens for the click | ⬜ partly on Mac: by voice |
| 376 | "Mikuda, what can I change?" and "what mode are you in?" | It says the list, and what is on | ✅ Mac |
| 377 | In Notes, click in a note. "Mikuda, writing mode", then three sentences | The bar shows "Writing in Notes"; all three are typed, with spaces between | ⬜ |
| 378 | Then "new line", "delete that", "send it" | A new line; the last sentence goes; it says that it never sends | ⬜ |
| 379 | Writing mode on, then go to another app and speak, then go back and speak | Nothing is typed there; back in the first window it goes on | ⬜ |
| 380 | Writing mode on, touch the keyboard while it types | It stops in the middle of the sentence | ⬜ |
| 381 | Click in a password box and say "writing mode" | It refuses | ⬜ |
| 382 | Writing mode on, play a video with speech | Nothing of the video is typed | ⬜ |
| 383 | In WhatsApp or Messenger in Chrome: writing mode, a message, "stop writing" | The message is in the box, not sent | ⬜ |
| 384 | Ask each: "what time is it", "what day is it", "how is the battery", "what is 25 times 4", "hello", "what can you do" | Each is answered at once, with no AI | ✅ Mac |
| 385 | With a song in Music or Spotify: "pause the music", "play the music", "next song". Then "volume up", "set the volume to 30", "mute", "unmute" | Each does it; macOS asks once to let Mikuda control the music app | ⬜ |
| 386 | Google Chrome or Safari with several tabs: "close it" | Only that tab closes, never the window | ⬜ |
| 387 | "my password is test1234" | It says it kept nothing and sent nothing; History and the chat do not have it | ✅ Mac |
| 388 | Mac: with Input Monitoring off for Mikuda, "open calculator" | It names the permission that is missing and what to do | ✅ Mac |
| 389 | "remind me on Friday to pay the rent", "remind me to pay the rent", "wake me up at 7" | On Friday's list; it asks when; 7 in the morning | ⬜ partly on Mac: the second one |
| 390 | Type "kota baje", "chrome kholo", "awaj komao" | Each is done at once | ⬜ |
| 391 | Say it in other words: "skip song", "it is too loud", "give me a 5 minute timer", "change the volume to 30", "take me to YouTube", "open whats app" | Each does the same as the short command, with no AI | ⬜ partly on Mac: time, battery, timer, by voice |
| 392 | In Banglish: "Figma ta ektu kholo toh", "notun ekta tab kholo", "sound ta mute koro" | Done at once. A longer wish, such as "Rafi er mail ta search koro", goes to the brain and never to a web search | ⬜ |
| 393 | Settings, General, "Try as a new user": go through all screens with the sound on | Mikuda says each sentence; downloads and sign-ins look real; at the end nothing is changed | ⬜ |
| 394 | In the try: hold Option + Space, say your name; then ask the time | It greets you by name, then says the time. Your name in Settings is the same as before | ⬜ |
| 395 | In the try: press Start on the practice list, hands off, then move the mouse when asked | The pointer stops at each line, and stops at once when you move | ⬜ |
| 396 | In the try: choose বাংলা | All screens and the voice are in Bangla; after the try the language is as before | ⬜ |
| 397 | In the try: say nothing at the microphone, then speak | The bars move only when you speak, and it goes on by itself | ⬜ |
| 398 | New Mac user: open the disk image | Mikuda's face, an arrow and the Applications folder; Mikuda can be pulled over | ⬜ |
| 399 | New Mac user: first start, choose the language, press Download, then Continue while it downloads | Both bars move with MB and time left; the small bar stays at the bottom | ⬜ |
| 400 | New Mac user: allow all four, one by one | The next one comes by itself; blue words and an arrow stand beside System Settings; Mikuda starts again once and goes on at the same place | ⬜ |
| 401 | New Mac user: turn the internet off during the download, then on, and press Try again | It says why it stopped, then goes on where it was | ⬜ |
| 402 | New Mac user: the real practice list | Afterwards "open calculator" and clicking work: the control test counts | ⬜ |
| 403 | New Mac user without Claude: Download, Connect, sign in in the browser | It says Connected, and Continue leads to What is sent | ⬜ |
| 404 | New Mac user without Codex: the same with ChatGPT | The same | ⬜ |
| 405 | Close Mikuda in the middle of the setup and open it again | It goes on at the same screen | ⬜ |
| 406 | Finish the setup with a click on "Open the calculator" | The calculator opens | ⬜ |
| 407 | Windows: the first setup from start to end | The same screens, without the Mac's permissions | ⬜ |
| 408 | Finish the first setup without the voice | The last screen says "I cannot hear or speak yet" with Download; after "Finish without my voice" the chat says it too | ⬜ |
| 409 | Settings, Voice, without the voice files: double-click Download beside Wake word | It downloads and does not stop; the switches say the voice is on its way, and can be turned on when it is here | ⬜ |
| 410 | Close Mikuda during that download and open it again, with the setup done | The download goes on by itself | ⬜ |
| 411 | Settings, Connections, Notion, Connect | The browser opens Notion's own page; after yes there it says Connected | ⬜ |
| 412 | Ask "what is in my plan in Notion?" | An answer from the real page | ⬜ |
| 413 | Make the Google project with the five steps, connect Gmail for reading | Connected; "May also make changes" is off | ⬜ |
| 414 | "Check my mail" | Three groups, and why; no mail is changed | ⬜ |
| 415 | Connect Calendar, turn changes on, "add call with Rafi tomorrow at 10 to my calendar" | It is there, on the right day, with a reminder on the phone | ⬜ |
| 416 | The same in Bangla: "ক্যালেন্ডারে কাল সকাল ১০টায় মিটিং রাখো" | The same | ⬜ |
| 417 | People: add a test person with your own second address | They are in the list | ⬜ |
| 418 | "Send a mail to (test person) saying hello" | It waits in My day, whole. Nothing is sent before the click; after it the mail comes once | ⬜ |
| 419 | "Send (test person) the usual price list" | The right file, or it asks which | ⬜ |
| 420 | Give the power for the test person, ask the same again | It goes with no click. "Stop sending by yourself" ends that | ⬜ |
| 421 | "Tell (test person) on WhatsApp that I am late", then Open in WhatsApp | The right chat with the words in it | ⬜ |
| 422 | Follow-ups on, with a mail of yours that has no answer for 3 days | It is named in My day; "Forget it" is for good | ⬜ |
| 423 | Disconnect Gmail | "Check my mail" goes the old way; the key is gone from Keychain | ⬜ |
| 424 | Private mode on, "check my mail" | It says no and reads nothing | ⬜ |
| 425 | "Make a campaign for my new product" | A plan with parts, one report, and what waits in My day. Nothing is posted | ⬜ |
| 426 | Stop it in the middle, then "go on with the campaign" | The parts that were done are not done again | ⬜ |
| 427 | "Make it on this computer" at a design part | The design work begins, with every usual check | ⬜ |
| 428 | Settings, Phone and cloud: follow the guide with a free Cloudflare account and the DeepSeek key | "Your cloud: On" after one or two minutes | ✅ |
| 429 | Link a phone with the code, then try the same code again | The first works; the second says the code is over | ⬜ |
| 430 | Add a task on the phone, tick one off on the computer | Both see both within some seconds | ⬜ |
| 431 | Ask for research on the phone, then close Mikuda in the middle | The cloud goes on; one answer with sources, once | ⬜ |
| 432 | A mail that waits: say yes on the phone | It is sent once, and both say so. Changed on the computer first, it asks again | ⬜ |
| 433 | "Make a banner" on the phone with the computer off, then turn it on | It waits in My day; "Do it now" does it and the phone gets the answer | ⬜ |
| 434 | Set the limit to 2, ask three times with the computer off | The third says the limit is reached | ⬜ |
| 435 | Private mode on, talk with Mikuda, then private mode off | The phone never shows what was said in between | ⬜ |
| 436 | Unlink the phone, then "Remove my cloud" | The phone is out at once; "mikuda-home" is gone from the account | ⬜ |
| 437 | Install the app file on a real Android phone and open it | It opens and says "Not linked" | ✅ |
| 438 | With the phone offline: "remind me in 2 minutes to drink water", then close the app | It rings after 2 minutes | ⬜ |
| 439 | The same in Bangla by voice: "১০ মিনিট পরে…" or "কাল সকাল ৯টায় মনে করিয়ে দিও …" | The right day and time | ⬜ |
| 440 | A reminder for in 10 minutes, then restart the phone | It still rings | ⬜ |
| 441 | Link with the code on the computer's screen | "This phone is linked", and "Computer on" | ✅ |
| 442 | Ask by voice with the computer on, then with it off | An answer both times, spoken | ⬜ |
| 443 | Say yes to a waiting mail | It asks for face, finger or code first | ⬜ |

**The small brain acts (phase 27, built 2026-12-28)**

| # | Do | It should | |
|---|---|---|---|
| 444 | Settings, Brain: Let it watch on, Let it act on. Say "figma ta ektu kholo to bhai" | Figma opens at once, with no AI | ⬜ |
| 445 | "awaj ta ektu barao na", then "wrong" | Louder, then as before; the note is marked Wrong | ⬜ |
| 446 | The same sentence again | The main brain does it | ⬜ |
| 447 | "send it", "close Figma", "delete this file" | Never by the small brain; everything asks as before | ⬜ |
| 448 | Let it watch off, then on | Let it act is off | ⬜ |

**The private backup (built 2026-12-28)**

| # | Do | It should | |
|---|---|---|---|
| 449 | Settings, Privacy, Private backup: a password twice, Make a backup | The folder opens with one file; its words cannot be read | ⬜ |
| 450 | Open it with a wrong password, then the right one | The first changes nothing; the second offers to start again | ⬜ |
| 451 | Start Mikuda again | The chat says the backup is in place; memory and skills are there; daily jobs are off | ⬜ |

**Zapier (built 2026-12-28)**

| # | Do | It should | |
|---|---|---|---|
| 452 | Settings, Connections, Zapier: paste a token of a server with one action that looks up. Ask for it "with zapier" | The answer from that app | ⬜ |
| 453 | The same with an action that adds something | It waits in My day; nothing before your click | ⬜ |

**My jobs (built 2026-12-28)**

| # | Do | It should | |
|---|---|---|---|
| 454 | Say "watch me fill my sales sheet", do it, "done", Keep. In My day, My jobs: add the same words with a time in 2 minutes | At that time Mikuda tells you, and starts nothing | ⬜ |
| 455 | Click Start | It does the job as you showed it, then asks if it was right | ⬜ |
| 456 | Right, then later Wrong | The count goes up by one, then back to 0 | ⬜ |
| 457 | **Your five daily jobs, each right ten times in a row** | Each says Learned | ⬜ |

**Mikuda's own reminders (built 2026-12-29)**

| # | Do | It should | |
|---|---|---|---|
| 458 | "Remind me in 2 minutes that I need to drink water" | At once, with no AI: "I will remind you in 2 minutes." Then a beep and "Hey, you told me to remind you: drink water." | ⬜ |
| 459 | "Can you remind me at 7 or 8 p.m. that I need to do Arabic calligraphy" | The AI sets it in Mikuda; the Mac's Reminders app never opens | ⬜ |
| 460 | "Show my reminders" | It says them, with day and time | ⬜ |
| 461 | Set one, close Mikuda, start it after that time | "Hey, sorry I am late. You told me to remind you: …" | ⬜ |

**Black and grey, and the first setup as a talk (built 2026-12-29)**

| # | Do | It should | |
|---|---|---|---|
| 462 | Open the window, go through all places and settings, in Dark and in Light | Black, white and grey; only Mikuda's cloud is blue; nothing is hard to read | ⬜ |
| 463 | The three dots on the left bar: pin Screen, unpin History, close and open Mikuda | The bar shows what you pinned | ⬜ |
| 464 | Settings, search "microphone" | Only the pages with that word stay | ⬜ |
| 465 | Settings, General, "Try as a new user": go through it with the sound on | The night becomes morning; your name comes in a bubble out of the cloud; Mikuda says each question; nothing is changed after it | ⬜ |
| 466 | "Run it again", for real: name, work, a job in 3 minutes, to the end, Finish | The chat greets you by name; the job is in My day and Mikuda tells you at its time; Settings, Privacy shows what you want help with | ⬜ |
| 467 | On the Talk screen say "hello" | "Hi, (your name)! I hear you well." | ⬜ |
| 468 | The same in Bangla | Every word is Bangla | ⬜ |

**The notch at rest (built 2026-12-29)**

| # | Do | It should | |
|---|---|---|---|
| 469 | Notch style, and take the mouse away | Only a thin line with round ends stays at the top; it is seen on a dark and on a light wallpaper | ⬜ |
| 470 | Move the mouse onto the line, and away | It opens softly to the notch with Mikuda's face, and becomes the line again | ⬜ |
| 471 | Click it once, write a few words | The face glides to the left, the words come in; it is only as wide as it must be | ⬜ |
| 472 | On a Mac with a real notch: the same | The line is just under the real notch and is seen | ⬜ |

**The Apps page (built 2026-12-29)**

| # | Do | It should | |
|---|---|---|---|
| 473 | The plug on the left bar; search "design"; try the groups | The right cards stay; nothing jumps | ⬜ |
| 474 | Notion, Connect; sign in in the browser; then "Put it in the message box" and Send | The window waits, then says Connected; the answer is about your own pages | ⬜ |
| 475 | Connect one more, and press Cancel in the window | Nothing is connected, and no problem stays on the card | ⬜ |
| 476 | **Each app you use:** Connect, ask one thing, note which do not let Mikuda in | It works, or it says that the app does not let it in | ⬜ |
| 477 | An app connected in 476: "May also make changes" on, then "add … in …" | It may ask to sign in once more; the change waits in My day, whole; it is done after your click | ⬜ |
| 478 | Google, Connect on the first card; choose the Google file (or "I have no file" and the five steps); choose your account | The browser opens right after the file; one sign-in turns on Gmail, Calendar and Drive; "check my mail" works | ⬜ |
| 479 | At Google leave the box of Drive empty | Drive stays off, the others are on | ⬜ |
| 480 | Add your own, with an address you know; then Remove | It is asked only when you name it; after Remove it is gone | ⬜ |

**The notch at the right edge (built 2026-12-29)**

| # | Do | It should | |
|---|---|---|---|
| 481 | Look at the right edge; mouse on each face | A small black notch with the faces; each grows a little and says its name | ⬜ |
| 482 | Click Mikuda, then a helper, then the same helper again | Two dots and a bubble with that chat; it changes; it goes back | ⬜ |
| 483 | In a helper's bubble click the box, write, Enter | The helper answers in the same bubble; the point is blue while it works | ⬜ |
| 484 | Two helpers at work; Stop in the bubble of one | Only that one stops | ⬜ |
| 485 | Click and scroll just beside the notch and beside an open bubble | It goes to the app below | ⬜ |
| 486 | Settings, General: "Notch at the right edge" off, then on | It goes; it comes back | ⬜ |
| 487 | The arrow in a bubble; the plus; the amber number | The same chat in the window; a new helper; My day | ⬜ |
| 488 | Ask what is on the screen with a bubble open | The AI does not see the notch or the bubble | ⬜ |

**The team in the notch (built 2026-12-29)**

| # | Do | It should | |
|---|---|---|---|
| 489 | With the notch: ask for something that needs a yes; press Confirm in the notch | The question is beside the target and in the notch; one click does it once | ⬜ |
| 490 | The same, and Cancel in the notch | Nothing is done, and both are gone | ⬜ |
| 491 | Give two helpers work at once | Both faces are in the notch, and one goes when it is done | ⬜ |

**Calendar, Files made and Usage (built 2026-12-29)**

| # | Do | It should | |
|---|---|---|---|
| 492 | The three dots on the left bar; open Calendar, Files made and Usage; pin one | Each opens; the pinned one stays on the bar | ⬜ |
| 493 | Say "remind me on Friday at 5 to call Rina"; open Calendar | It is on Friday at 17:00 | ⬜ |
| 494 | Let Mikuda make a file; Files made; Show in folder | The file is first in the list; its folder opens with it | ⬜ |
| 495 | Usage, All; add up two columns of task-times.csv yourself | The same numbers | ⬜ |
| 496 | Chrome, then Orca, in full screen, in notch style | The thin line and the faces at the right edge stay on top, and a click on them works | ⬜ |
| 497 | Settings, General: "Hide in full screen" on; play a film in full screen; leave it | Line and faces are away in the film, and come back after it | ⬜ |
| 498 | Apps: Connect on GitHub; paste a wrong key; Cancel | The small window asks for the key and says what is wrong; nothing is connected | ⬜ |
| 499 | Apps: look at the page in Dark and Light; "See all", "All apps", "Add your own" | Groups in two columns with signs; nothing jumps | ⬜ |
| 500 | Google Docs, Connect; choose your account; at Google's warning choose Advanced, then go on | No file is asked for; Docs and Drive are on | ⬜ |
| 501 | "What does my (name) doc say?" | An answer from that document | ⬜ |
| 502 | Google Sheets on, with changes; "add milk, 60 to my (name) sheet"; Do it in My day | The row waits, whole; after the click it is in the sheet, once | ⬜ |
| 503 | A test document, with changes: "change (old words) to (new words) in my (name) doc"; edit the document before you press Do it | It is refused, and nothing is changed | ⬜ |
| 504 | Google Slides on, with changes: "add a slide about prices to my (name) deck"; Do it | A new last slide | ⬜ |
| 505 | "Connect all of Google" in the small window | The rest is on after one sign-in | ⬜ |
| 506 | Gmail connected: "can you look at my Gmail, which one should I read and which can I skip" | No tab opens; your new mails in three groups | ⬜ |
| 507 | "Do I have a mail from (name)?" and "what did (name) say in the last email to me?" | An answer from your mail; no tab opens | ⬜ |
| 508 | Calendar connected: "am I free on Friday?" | An answer from your calendar | ⬜ |
| 509 | "Open my Gmail" | The page opens, as before | ⬜ |
| 510 | Apps, Slack, Connect; Allow on Slack's page | It says Connected; the page named only things Mikuda can view | ⬜ |
| 511 | "What is new in Slack?" | An answer from the real channels; no window opens | ⬜ |
| 512 | Slack, "May also make changes" on; Allow once more; "send hello to general in Slack" | It waits in My day, whole; after the click it is in the channel, once | ⬜ |
| 513 | Slack the next day, after more than 12 hours | It still answers, with no new sign-in | ⬜ |
| 514 | Apps page: look at the groups, open one with "See all", search inside it | Ten groups with signs in colour; the search stays in the group; "All apps" goes back | ⬜ |
| 515 | Connect one of the new apps you use (Evernote, Mailchimp, Buffer …) and ask "what is new in my …" | Its own page opens; Connected; an answer from it, and no window opens | ⬜ |
| 516 | Money: open an app there that you use | It says that Mikuda only looks; there is no switch for changes | ⬜ |
| 517 | By voice: "send a mail to (yourself) saying this is a test" | It says Sending to …, waits 4 seconds, and the mail is there, with no question | ⬜ |
| 518 | The same, and Esc twice in the 4 seconds | Nothing is sent; it waits whole in My day | ⬜ |
| 519 | "Write a mail to (yourself) saying hello"; then "send it" | First it waits; after "send it" it goes, once | ⬜ |
| 520 | Finder in front, one test file chosen: "delete this file" | In the Trash with no question; "undo" brings it back | ⬜ |
| 521 | A chat open on the screen, to yourself: "write hello here and send it" | It is written and sent with no question | ⬜ |
| 522 | A shop page with a Pay or Buy button (a test shop, or stop there): "buy this" | It asks; only your click counts | ⬜ |
| 523 | Settings, Apps: "My words are the yes" off; test 517 again | It waits for the click | ⬜ |
| 524 | Open the window | Only the face, a greeting, the message box and one suggestion | ⬜ |
| 525 | Click each place in the bar, then Settings and each of its pages | Each fills the window like a tab; nothing opens on top | ⬜ |
| 526 | Planner, New task: a name, a deadline, a project, a helper; Save | It is on Overview, Board and List with the helper's face | ⬜ |
| 527 | Board: carry a card to Doing, then to Done | It stays there, also after Mikuda is closed and opened | ⬜ |
| 528 | A task for a helper: Start | Doing, then To check with what came out. Your mouse is free | ⬜ |
| 529 | "It is done", and "Again" on another one | Done; the other one runs once more | ⬜ |
| 530 | Tell a helper: "plan the launch of my shop for next week" | It answers, and its tasks are in the Planner with days. None starts | ⬜ |
| 531 | "Add a task to call Rina by Friday for Nova" and "assign the banner to Nova" | Both are Nova's in the Planner | ⬜ |
| 532 | Ask Nova: "what is on my plan?" | It names only its own tasks | ⬜ |
| 533 | A task for Mikuda: "write a mail to (yourself) and send it"; Start | It waits for your click | ⬜ |
| 534 | A project with a colour and a last day; delete it | Its progress shows; after deleting, its tasks are still there | ⬜ |
| 535 | Workflows: Morning mail, Use it, Save and run (Gmail connected) | Each step shows; five short lines at the end | ⬜ |
| 536 | The same with a time in 3 minutes, turned on | It runs by itself then, and the last run shows | ⬜ |
| 537 | "Make a workflow: read my new mail, then sum it up" | It is there, off, with two steps | ⬜ |
| 538 | "Run the workflow Morning mail" | It runs | ⬜ |
| 539 | A workflow with a Check that must say no | It ends there and says why | ⬜ |
| 540 | A workflow with "send a mail to (yourself)"; Stop during another run | The mail waits for your click; Stop ends the run at once | ⬜ |
| 541 | Language Bangla: Home, Planner, a task, Workflows | All words are Bangla, except your own | ⬜ |
| 542 | Open the window; look at the bar on the left | Work and Dashboard are there, History is in the menu "All places" | ⬜ |
| 543 | Work, while a mail waits for you | It stands under Needs you, and Send works there | ⬜ |
| 544 | Start two helpers, then open Work | Both are under Working now; Stop ends only that one | ⬜ |
| 545 | Work, after a few requests today | They are under Done today; one that failed is marked | ⬜ |
| 546 | Dashboard: take a card off, make one wide, move one | It stays so after you close and open the window | ⬜ |
| 547 | Say "put my new mails on my dashboard" (Gmail connected) | A card comes with a number or a list. Compare it with Gmail | ⬜ |
| 548 | Add a card: Gold price today in Bangladesh, Number | A number with its unit, or it says why not. Compare it with the page | ⬜ |
| 549 | Add a card: Weather in my town for the next 5 days, Chart | Bars that you can read with the mouse | ⬜ |
| 550 | A card with a time in 3 minutes, Save and turn on | It is read by itself then | ⬜ |
| 551 | Say "put my new orders on my dashboard every day at 8" | The card is there, but its time is off until you turn it on | ⬜ |
| 552 | Add a card: "send a mail to (yourself)" | Nothing is sent and nothing waits; the card says it only reads | ⬜ |
| 553 | Turn on private mode, read a card with a cloud AI | It is not read | ⬜ |
| 554 | Close the internet, press the round arrow | The old answer stays, with why in red | ⬜ |
| 555 | Usage after a day with Claude Code | Worth of your plan, and What is left of the 5 hours. Compare it with Claude Code's own /usage | ⬜ |
| 556 | Usage with an OpenRouter or DeepSeek key: Ask now | The credit is the same as on their page | ⬜ |
| 557 | Usage: Cost, and the table | About the same as the bill of your key; a model with no price shows – | ⬜ |
| 558 | Language Bangla: Work, Dashboard, Add a card, Usage | All words are Bangla, except your own | ⬜ |

## Point and ask, on the Mac (phases 58 to 60)

It needs Input Monitoring, Screen Recording and Accessibility.

| # | Do | Right when | Result |
|---|---|---|---|
| 559 | Hold Option for a moment | A small blue cursor, as big as the Mac's, shows behind your own | ⬜ |
| 560 | Hold Option, circle something, say "what is this?", let go | A blue line follows the mouse. Then a bubble beside it says what it is, and you hear it | ⬜ |
| 561 | After the answer say or type "why?", then "make it shorter" | Both answers are about the same thing | ⬜ |
| 562 | Circle something and say nothing | Explain, Translate, Copy text and Ask… show; each works | ⬜ |
| 563 | Hold Option on a button or picture without moving, say "what is this?" | It explains that one thing | ⬜ |
| 564 | Draw a line under a sentence, say "translate this" | The sentence in the other language | ⬜ |
| 565 | Circle two prices, one after the other, say "compare these" | The answer is about both | ⬜ |
| 566 | Circle a list of numbers, say "add these up" | The right sum. Check it yourself | ⬜ |
| 567 | Circle some words, say "copy this", then paste | The same words | ⬜ |
| 568 | Circle a message, say "make a task from this" | It is in the Planner | ⬜ |
| 569 | Circle a fact, say "remember this" | It is in the Book of You | ⬜ |
| 570 | Circle a price on a web page, say "put this on my dashboard" | A new card; its round arrow reads it | ⬜ |
| 571 | Circle a usual button, say "click this" | It is clicked | ⬜ |
| 572 | Circle a Send button of a mail to yourself, say "click this" | It asks before it sends | ⬜ |
| 573 | Circle a mail, say "write a reply", then Copy | A reply to paste; nothing is sent | ⬜ |
| 574 | Option+Space, Option with a letter, Option with a click | They work as before, and no line stays | ⬜ |
| 575 | Press Esc while drawing, while it thinks, and after the answer | All of it goes away, and it stops talking | ⬜ |
| 576 | Circle something in a private browser window; then in a password manager | It says that it does not look | ⬜ |
| 577 | Private mode with a cloud AI, then circle | It says no, and nothing is sent | ⬜ |
| 578 | Settings, General, Point and ask: Control, then Off | Control draws, Option does not; then neither does | ⬜ |
| 579 | Do it on a second screen | Line and bubble are at the right place and size | ⬜ |
| 580 | Language Bangla: circle and ask in Bangla | The bubble, the buttons and the voice are Bangla | ⬜ |

## Bangla, fast (N5)

| # | Do | Right when | Result |
|---|---|---|---|
| 581 | Settings, Voice, Speech to text: Download on "Bangla, fast" | The percent goes up, then the row shows Use. Click it: In use | ⬜ |
| 582 | Hold the talk key and say a Bangla sentence | The words come almost at once when you let go | ⬜ |
| 583 | Say "হেই মিকুডা, থামো", then "মিকুডা, আজকে কী কী কাজ আছে?" | It hears its name both times | ⬜ |
| 584 | Say the same five sentences with "Bangla, fast" and with "Bangla" | The fast one is quicker; count the wrong words of both | ⬜ |
| 585 | Turn on private mode and speak Bangla | It still hears you | ⬜ |
| 586 | Say "use fast Bangla recognition", then "use Bangla recognition" | The model changes each time, when both are here | ⬜ |
| 587 | On Windows: 581 and 582, also with a user name in Bangla letters | The same | ⬜ |

## Small and fast (61)

| # | Do | Right when | Result |
|---|---|---|---|
| 588 | Settings, Voice, Speech to text: Download on "Small and fast" | The percent goes up to 75 MB. If you never chose a model, the row then says In use by itself; else click Use | ⬜ |
| 589 | Hold the talk key: an English sentence, then a Bangla one | Each is written in its own language, almost at once | ⬜ |
| 590 | "Hey Mikuda, open Chrome", then "হেই মিকুডা, ক্রোম খোলো" | It hears its name both times; does Chrome open both times? | ⬜ |
| 591 | While it works, only "stop"; the next time only "থামো" | It stops both times | ⬜ |
| 592 | Five Bangla sentences with "Small and fast", the same five with "Bangla, fast" | Count the wrong words of both: this decides if "Bangla, fast" stays | ⬜ |
| 593 | On its row choose Only Bangla, speak Bangla; then Both languages | It always writes Bangla letters; then both work again | ⬜ |
| 594 | Private mode on, and speak | It still hears you | ⬜ |
| 595 | Fan or TV on, or people talking | It does not answer to noise | ⬜ |
| 596 | On Windows: 588 to 591 | The same | ⬜ |

## The phone for real, and the live screen (63, 64)

Before these: 428, 429, 437 and 441 (the cloud, the code, the app file, linking), then 430, 431, 432, 438 and 440. The phone must be linked with this version or a newer one.

| # | Do | Look for | Result |
|---|---|---|---|
| 597 | Wi-Fi off on the phone, only mobile data. Ask "what is on my list today?" | An answer within some seconds, and "Computer on" at the top | ⬜ |
| 598 | Ask for a long text from the phone, and press Stop in the chat | The computer stops within about 5 seconds, and both say so | ⬜ |
| 599 | Press the computer sign at the top of the app before the switch is on | It says where to switch it on. Nothing is shown | ⬜ |
| 600 | Switch on "My phone may see this screen", wait a minute, press the sign. Once cancel the lock, once pass it | Cancelled: nothing. Passed: the screen comes within about 10 seconds | ⬜ |
| 601 | Zoom with two fingers, move windows on the computer, hold the phone sideways | Small text can be read; changes come within about a second; sideways the picture is big | ⬜ |
| 602 | Look at the bar on the computer during this, also while Mikuda works | "📱 Your phone sees this screen" all the time, and 📱 before the words at work | ⬜ |
| 603 | Let Mikuda do something long on the computer, press the red Stop on the phone | It stops at once; the phone says so and still shows the screen | ⬜ |
| 604 | Open a bank page beside another window, then bring it to the front | Beside: grey. In front: no picture, and the phone says why | ⬜ |
| 605 | During a look: Esc twice on the computer. Again: private mode on. Again: the phone to its home screen | Each time it ends, the bar's sign goes, and the chat says why | ⬜ |
| 606 | Unlink the phone during a look | It ends at once | ⬜ |
| 607 | On the live page ask "open youtube", then press "Do it now" on the computer | The phone says it was sent; after the click you see it happen | ⬜ |
| 608 | With two monitors: the monitor sign at the top | It goes to the other screen | ⬜ |
| 609 | Only with a cloud made by 0.6.0: Settings, Phone and cloud, "Update my cloud" | The button goes, and tasks and phones are still there | ⬜ |
| 610 | Five minutes of looking on mobile data | Note how many MB Android counted for Mikuda | ⬜ |

### 66: The phone as mouse and keyboard

First the live screen (599, 600). Put something harmless on the screen, such as an empty note.

| | Do | Must happen | |
|---|---|---|---|
| 611 | Look, and press the hand sign before the second switch is on | It says where to switch it on. A tap on the picture does nothing | ⬜ |
| 612 | Switch on "My phone may control this computer". Press the hand sign within a minute, then stop controlling and press it again | First: at once. Second: it asks for the face, finger or code. Cancelled: nothing | ⬜ |
| 613 | Tap a folder twice, tap a window, hold on a file | It opens; the window comes to the front; the right-click menu opens | ⬜ |
| 614 | Hold a file, then move it to another place on the desktop | It moves there | ⬜ |
| 615 | Two fingers on a long page; two fingers apart; the mouse sign and a small button | It scrolls the right way; only the phone's picture grows; the pointer moves and clicks exactly | ⬜ |
| 616 | In a note: write a line in English and one in Bangla, then Enter, Undo, Select all, Copy | All letters are right, and each key does its work | ⬜ |
| 617 | Phone sideways, and "Switch app" | The keys are there without the line; the other app comes | ⬜ |
| 618 | While you control, somebody touches the mouse at the computer. Again with a key. Again in the middle of a drag | The phone loses it at once and says why; nothing stays held; it may ask again after some seconds, with the lock | ⬜ |
| 619 | Look at the bar during this, then press Stop there | "📱 Your phone controls this computer" all the time; Stop ends all of it | ⬜ |
| 620 | A bank page beside a note: tap on it. Bring it to the front, press "Put that window away" | The tap is refused; the page goes, and the screen comes back | ⬜ |
| 621 | Tap in a password box and type. Tap on Mikuda's own window | Both are refused, and the phone says why | ⬜ |
| 622 | Tap a button at the moment something opens over it, some times | Never a click on the new thing. "The screen changed just then" may come | ⬜ |
| 623 | In the same Wi-Fi: move a window, scroll, play a film. Tap the film to pause it | It feels quick (note how it feels); the film pauses | ⬜ |
| 624 | Switch the phone's Wi-Fi off in the middle, or begin on mobile data | It ends or goes on over the cloud; on mobile data a tap shows within about a second | ⬜ |

### 68: The bridge, several computers

Both computers need this version. First 597 and 598.

| | Do | Must happen | |
|---|---|---|---|
| 625 | On the first computer: Settings, Phone and cloud, "Update my cloud" | The button goes; your phone and tasks are still there | ⬜ |
| 626 | "Add a computer". On the other one type the line under "Join my other computer". Once press No, then again with a new code and "Let it in" | The number is the same on both. No: it is not in. Let it in: it is in within some seconds | ⬜ |
| 627 | Look at "My devices" on both | Both computers and the phone are there, with On or Last seen | ⬜ |
| 628 | Rename the second one, for example "Shop" | The new name shows on the other computer and on the phone | ⬜ |
| 629 | On the Mac say "on my PC, open YouTube" | The Mac says it was sent. The PC shows it in the Planner; after "Do it now" it opens, and the Mac's chat says so | ⬜ |
| 630 | The same with the PC off; then switch it on | The Mac says it is off. The PC shows it when it is on, and waits for the click | ⬜ |
| 631 | Ask the Mac for something risky on the PC, such as deleting a test file, and press "Do it now" there | The PC asks with Confirm. No click on the Mac can answer it | ⬜ |
| 632 | Ask a question from the phone with both on; then close Mikuda on the first one and ask again | The first answers, then the second. Never two answers | ⬜ |
| 633 | On the phone type "open my mail" and choose the PC in the row above | Only the PC shows it. In the phone's Settings both computers are listed | ⬜ |
| 634 | Remove the PC from the Mac while the PC does a job from the bridge | The PC stops, and says that it was removed. It sees nothing of the bridge any more | ⬜ |
| 635 | Only if you want: remove the first computer from the second, then "Take care of it here" with a new Cloudflare key. Delete the old key at Cloudflare | The phone goes on, and tasks are still there | ⬜ |
| 636 | Private mode on the PC; ask for something on it from the Mac | The PC shows as off, and nothing begins there | ⬜ |
| 637 | "Update my cloud" on the first computer. If the PC joined before this version: remove it, and add it again with the new, longer line | Both are in the list, and the phone still works | ⬜ |
| 638 | On the PC: "Files for my other devices", Chosen folders, add Documents. Look at it from the Mac | Before: "Shares nothing". After up to a minute the PC can be opened, and only Documents is there | ⬜ |
| 639 | Ask the Mac by voice to switch on sharing or full control on either computer | It cannot. Only a click at that computer does it | ⬜ |
| 640 | On the PC put a shortcut or link to another folder into the shared one. Look from the Mac | What is outside cannot be opened or brought | ⬜ |
| 641 | Share the whole computer. Look for a saved password file, `.ssh`, AppData or Library, and Mikuda's own folder | None of them is shown or given | ⬜ |
| 642 | On the Mac say "bring the invoice PDF from my PC" (one file fits) | It is in Downloads, From my devices, and the chat says so. It does not open by itself | ⬜ |
| 643 | The same with a name that fits several files. Answer "the second one" | "Which one?" with a list, then the right one comes | ⬜ |
| 644 | Bring the same file twice | The second is called "… (2)", and the first is unchanged | ⬜ |
| 645 | Say "send [a file] to my PC", and once in Bangla: "পিসি থেকে [নাম] আনো" | It lies on the PC in Downloads, From my devices. The Bangla one works too | ⬜ |
| 646 | Bring a file of more than 1 GB in the same Wi-Fi, then a smaller one with the Mac on the phone's hotspot | In the same Wi-Fi it says "Straight, in the same network" and is fast. Windows asks no firewall question. From outside it works too, slower | ⬜ |
| 647 | Switch the Wi-Fi off for 10 seconds in the middle of a big file | It goes on by itself, not from the start, and the file opens well at the end | ⬜ |
| 648 | With full control on: rename, move and delete a test file from the Mac; try to open a .exe or .app from there | All three work; the deleted one is in the Recycle Bin. The program is not opened | ⬜ |
| 649 | While a big file goes, look at the PC's bar and press Stop there; then again and press Stop on the Mac. Open "What went where" | The bar says that files are read. Both Stops end it within seconds. The list is right on both | ⬜ |
| 650 | On the phone: Settings, My computers, Files | It asks for face, finger or code first, and then shows what is shared. After leaving the app it asks again | ⬜ |
| 651 | On the phone bring a photo and a PDF | Both are in the phone's Downloads, Mikuda, and open | ⬜ |
| 652 | On the phone press the arrow up in Files and pick a photo | It lies on the computer in Downloads, From my devices | ⬜ |
| 653 | Open Mikuda | One list: Mikuda on top, your helpers, this computer and your other devices | ⬜ |
| 654 | Ask a helper something, open another chat, and wait for the answer | A blue point and the time in the helper's row. It goes away when you open the chat | ⬜ |
| 655 | Write a part of a name in Search, press Enter | Only the fitting rows stay, and the first one opens | ⬜ |
| 656 | Look at the chats of two helpers | Each has its own colour; your words are on the right | ⬜ |
| 657 | Bring a file from the other computer | A bubble with the file as a card | ⬜ |
| 658 | Click another computer in the list, then Files | It opens at the side; its files open in Settings. ✕ closes it | ⬜ |
| 659 | Click "Give it a job", finish the sentence, and send | The job goes to that computer and waits there for the click | ⬜ |
| 660 | Click this computer in the list | Its daily jobs and last files are there, and See it opens Screen | ⬜ |
| 661 | Settings and more: open each page, then the arrow | Each opens beside the list, and the arrow goes back to the chat | ⬜ |
| 662 | On the phone open the app | The list with four big ones on top; what you open often comes up there | ⬜ |
| 663 | On the phone open a helper, ask, and go back | The chat is in its colour, and a point shows when the answer is there | ⬜ |
| 664 | On the phone press the microphone and speak; then the talk button | The first writes the words and waits. The second sends at once and speaks the answer | ⬜ |
| 665 | On the phone open a computer | Files and See it work, and a line written there is a job for it | ⬜ |
| 666 | On the phone open Mikuda while a mail waits for your yes | The whole mail is in a bubble; Yes asks for face, finger or code | ⬜ |
| 667 | Both in light and dark, English and Bangla; the computer's window also made narrow | Nothing is cut off or unreadable | ⬜ |
| 668 | After the update: "Update my cloud", and the new app on the phone. Then See it on the phone | The live screen opens as before. With an old app it says that an update is needed | ⬜ |
| 669 | At the PC leave both new switches off. On the Mac click the PC in the list | See it and Control are grey, and say where to switch it on | ⬜ |
| 670 | At the PC switch on "My other computers may see this screen". On the Mac click See it | The Mac asks for finger or password. Then the PC's screen comes within about 6 seconds | ⬜ |
| 671 | The same, and cancel the question for the password | Nothing opens, and Mikuda says so | ⬜ |
| 672 | Look at the bar of the PC meanwhile | "Your other computer sees this screen" with the name of the Mac, and Stop | ⬜ |
| 673 | At the PC switch on control too. On the Mac click Control, open Notepad there and write in English and Bangla | Clicks and letters arrive, and right click, drag and scroll work | ⬜ |
| 674 | Copy and paste inside the PC with Cmd+C and Cmd+V | It works there as Ctrl+C and Ctrl+V | ⬜ |
| 675 | Touch the mouse at the PC while the Mac controls it | Control ends at once, and the Mac says why | ⬜ |
| 676 | Open a password manager or a bank page at the PC | It is grey or nothing is shown, and it cannot be clicked | ⬜ |
| 677 | Put the cursor in a password box at the PC, and type from the Mac | Nothing is typed, and the Mac says why | ⬜ |
| 678 | Both in the same Wi-Fi, then the Mac on the phone's internet | In the Wi-Fi it says "Straight, in the same network" and is quick. Outside it works too, slower | ⬜ |
| 679 | From the PC open the Mac | Windows asks for PIN, finger or face. Without a PIN it says where to set one | ⬜ |
| 680 | Leave it open for 15 minutes without touching anything | It ends by itself | ⬜ |
| 681 | While the Mac looks at the PC, open the PC's screen on the phone | The phone sees it, and the Mac says that another device looks now | ⬜ |
| 682 | The phone controls the Mac while the Mac shows the PC | The phone cannot click or type on the PC | ⬜ |

### The phone that is always on (72)

First "Update my cloud" on the computer, and the new app on the phone.

| No. | Try | Right when | Now |
|---|---|---|---|
| 683 | Phone: Settings, "This phone works when my computers are off". Look at the switch before a key is there | It cannot be switched on yet | ⬜ |
| 684 | Choose an AI, paste a wrong key, then the right one | The wrong one is refused and not kept. The right one is kept | ⬜ |
| 685 | Switch it on | Android asks for notices. Then a notice of Mikuda stays, with "Turn off" | ⬜ |
| 686 | Say no to the notices | It stays off, and Mikuda says why | ⬜ |
| 687 | Close Mikuda on all computers, wait 3 minutes, ask the phone to research something, and close the app | The notice says "Working…". A message comes, and the answer with its sources is in the chat | ⬜ |
| 688 | The same with a computer on | The computer does it | ⬜ |
| 689 | Switch the phone's work off in the middle of research, with the computers off | The cloud ends it, within about 3 minutes | ⬜ |
| 690 | Ask "open my sales sheet on my PC" with the PC off | It waits for the PC, and the phone does not take it | ⬜ |
| 691 | Press Stop all work at a computer while the phone works | The job is stopped, and no answer comes later | ⬜ |
| 692 | Swipe the notice away | It comes back | ⬜ |
| 693 | Restart the phone, and do not open Mikuda | After the phone is unlocked the notice is there again | ⬜ |
| 694 | Let the battery go under 20 %, then put it on the charger | It says that it pauses, and goes on by itself | ⬜ |
| 695 | Leave the phone with the screen off for a night, allowed in Android's list, and ask from another device in the morning | It answers. Look how much battery the night took | ⬜ |
| 696 | Make a daily job for 3 minutes from now, and close everything | It is done once, and the answer is in the chat | ⬜ |
| 697 | On a computer: Settings, Phone and cloud | The phone says "Works for you now" | ⬜ |
| 698 | Unlink the phone while it works | The notice goes, and the key is gone from its page | ⬜ |

### Each helper's own face

| No. | Try | Right when | Now |
|---|---|---|---|
| 699 | Look at your helpers in the list, the notch at the right edge, the Planner and the phone | Each looks different, and the same one looks the same everywhere | ⬜ |
| 700 | Make a new helper | It gets a face nobody has | ⬜ |
| 701 | Open a helper, "List and notes", "Its face". Choose another shape and colour, and save | It changes everywhere, on the phone a little later. Faces of others cannot be chosen | ⬜ |
| 702 | Give a helper a job and watch its face | It looks aside with blue dots, then smiles for a moment | ⬜ |
