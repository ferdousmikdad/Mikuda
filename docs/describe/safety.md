# Safety: stop, take over, confirm, let go

**Build this first (N2), before anything can click or type.** Every other part obeys this file.

Lines marked **[new]** are better than the old version. They close holes found while writing this.

## 1. In one minute

- The user is always in charge. Touching the mouse or keyboard stops Mikuda's hands at once.
- **Esc twice** stops everything, at any moment.
- Risky actions wait for a **real click** on Confirm. Nothing else can say yes: no voice, model, tool or app window. For some actions a real press of Tab will also do (section 7a).
- Whatever way work ends, no key or mouse button stays held down.
- If Mikuda cannot watch for the user, it does not act, and neither may the user's phone.
- In Background (12e) the user's hands are free, and using them does not pause it. Stop, Esc twice and a spoken "stop" always end it.

## 2. The states

| State | What it means | What can happen next |
|---|---|---|
| Ready | Waiting for a request | Work, listening, typing |
| Listening | Hearing the user | Work, ready |
| Running | Thinking or acting | Ready, asking, paused, stopped |
| Asking | Waiting for Confirm or Cancel | Running, paused, stopped |
| Paused | The user took over | Only the user can resume |
| Typing | The user types a request on the bar | Running, paused |
| Stopped | Emergency stop | Only the user can start again |

- **One place decides the state.** Other parts send it requests and never change the state themselves.
- **Only one piece of work runs at a time.** One exception **[new, phase 11c]**: a job, which never touches the screen, mouse or keyboard, may run beside it. See section 12c.
- While work runs, the decider must still answer stop, status, confirm, cancel and "the user moved". Work runs beside it, never inside it.
- When several things arrive at once, handle them in this order: time limits, then the user's hands, then clicks on Mikuda, then other controls, then finished work, then new requests.

## 3. Taking over

Counted only while Mikuda is running or asking. Background has its own rules, in 12e.

| The user does | While running | While asking |
|---|---|---|
| Presses any key | Pause | Cancel the question and pause |
| Presses a mouse button somewhere else | Pause | Cancel and pause |
| Presses a mouse button on Mikuda | Not a takeover: it is a click on the bar | Same |
| Scrolls | Pause | Cancel and pause |
| Moves the mouse more than 6 pixels | Pause | Nothing. They must reach Confirm |

- Letting go of a key or button is not a takeover. Only pressing is.
- The 6 pixels ignore a resting mouse that shakes. **[new]** Add up small moves over about 300 ms. The old version judged each tiny move alone, so a slow, steady hand was never noticed.
- **Mikuda's own clicks and keys never count.** Windows marks input made by programs. Also put our own private mark on everything we send, and check both.
- Input from another program, such as a remote control tool, is not the user's hand. It neither pauses nor confirms. Only the user's own linked phone has rules of its own: 12zh.
- Input that arrives while something else is being cleaned up, such as speech being cut off, still counts afterwards.

**After a pause:**
- The rest of the plan is thrown away. Resume does not continue it; the user asks again.
- The bar shows Paused and Resume. The user can use Resume, type or say a new request, or use the talk key.
- **[new] A model or outside tool can never resume.** In the old version a connected tool could ask to resume after the user took over. Only the user's own click, key, voice or typing may do it.

## 4. Esc twice

- Two real presses of Esc within **400 ms** stop everything, from any state.
- Holding Esc down sends repeats. Those count as **one** press.
- Presses made by Mikuda never count.
- One Esc while asking means Cancel.
- The keyboard watcher keeps only "Esc" or "some other key". It never records **what** was typed. Write a test for this.

## 5. If Mikuda cannot see the user's hands

- The watchers for mouse and keyboard must be running **before** the first action. If they cannot start, nothing acts.
- If a watcher stops or falls behind, stop everything and say so.
- If the window with Stop and Confirm cannot be shown, stop everything. An emergency stop must work even when that window is stuck.

## 6. Ending work cleanly

The same steps for every ending: pause, stop, time limit, error, crash of the work, or a newer request.

A newer request said while an action runs (changing course) lets that one action finish first, so there is never half a click or half a word, and starts no other action; then the work ends with these steps. Stop, Esc twice, taking over and time limits still end it at once. While the brain only thinks, or a question waits for Confirm, a newer request ends it at once.

1. Cancel the work. Any step it waits on must end quickly.
2. Give the request a new number. Anything that arrives with an old number is refused.
3. Forget the waiting question, the last screenshot, drawings and unfinished model replies.
4. Release every held key and button, the last one pressed first.
5. Stop the voice and throw away queued sound.
6. Show Mikuda's windows again if they were hidden.

- If one key cannot be released, still release the others, then keep trying that one. If it still fails, stay paused and show an error.
- This must work in the middle of a drag, with the mouse button down.
- Keep the list of held keys outside the work itself, so it survives if the work is killed.

## 7. Asking first

### What needs Confirm

| Action | Asks when |
|---|---|
| Keys | Delete or Backspace, alone or with others. Enter together with another key (Ctrl+Enter often sends) |
| Enter alone **[new]** | The front app is for chat or mail, or the stated reason is risky |
| Typing text | It contains a dangerous command word, see below. Or it has a new line and the front app is for chat or mail **[new]** |
| Click or drag | The name of the target is risky |
| Any request by name | Its name, target or expected result is risky |
| Files | Every delete, but see below. Moving or renaming more than 10 things. Undoing something Mikuda made, as that recycles it. The same when the undo comes from History **[new, phase 11b]** |
| A job **[new, phase 11c]** | Always, once, before it starts. After that it may move and rename more than 10 things inside its folder, as all of it can be undone. Recycling still asks |
| Screen-changing work handed to another assistant | Always, once, before it starts |

**[new, 2026-12-19, asked for by the user]** In a design or video app (Figma, Photoshop, Illustrator, InDesign, After Effects, Premiere Pro, Animate, Inkscape, GIMP, Krita, Blender, DaVinci Resolve, CorelDRAW, CapCut, Clipchamp, Canva, Kdenlive, Shotcut, Paint.NET, Paint, or a browser tab whose title ends in Figma, Canva or Photopea), Delete or Backspace **alone** asks nothing, and a reason with delete, erase, remove or trash does not make an action risky: removing a shape, layer or clip there is undone with Ctrl+Z. A button or menu item named Delete, Remove or Move to trash on an element asks nothing either **[new, 2026-12-20, asked for by the user]**. Delete with another key, removing an account, team, workspace, organization, member, subscription or plan, deleting permanently or for ever, emptying the trash, and money, sending, posting, sharing and access still ask. Files are never part of this.

**[new, 2026-12-20, asked for by the user]** When the user says to delete files (by voice or typing), up to 20 of them go to the Recycle Bin with no question if every one is on this PC's own fixed drive, where the Recycle Bin can give them back. Mikuda says what it removed and that "undo" brings it back. More than 20 files, a USB or network drive, deleting for ever, emptying the Recycle Bin, recycling that a job suggested, and undo from History still ask. On Mac this means the Trash of the start-up disk; Linux asks always.

**Risky names**, grouped by what can go wrong. Words with a star are **[new]**:

- Something is lost: delete, erase, remove, trash, reset*, format*, uninstall*
- Money is spent: pay, buy, purchase, checkout, order*, transfer*
- Others see it: send, publish, submit, post*, reply*, share*, unsubscribe*
- Someone gets access: allow, approve, permission, permissions, grant, revoke, sign out*

**Dangerous command words**, the same way:

- Deletes files: del, erase, rm, rmdir, rd*, remove-item, unlink, shred, truncate
- Destroys a disk: format*, diskpart, dd, mkfs, wipefs
- Changes who may use a file: icacls, chmod, chown, chgrp, setfacl, grant, revoke
- Runs something from the internet, or changes the system: curl*, iwr*, iex*, invoke-expression*, reg*, shutdown*, taskkill*

Match whole words, in any case, so "model" does not match "del".

### The big hole in the old version **[new]**

Models normally click by **position**, and a position has no name. So a click on a "Send" or "Delete" button was **not asked about**. Now:

1. Every click must say what it clicks, in a few words. Refuse a click with no name.
2. Before clicking, ask Windows (UI Automation) for the real name of what is at that point. Wait at most about 100 ms.
3. Ask for Confirm if **either** name is risky.
4. If Windows knows no name, use the model's. If the two clearly disagree, take a new screenshot and let the model look again. **[new, 2026-12-19, for speed]** Except a click the model names "canvas" (or artboard, drawing area, frame area, empty area): on a drawing surface Windows names the layer under the point, so another name is no sign of a wrong place. Rule 3 still holds: a risky name from Windows there still asks for Confirm.

Never trust only the model's name: a page could trick it into calling "Pay" something else.

### How asking works

1. Let go of anything held, and take a screenshot.
2. Show what will happen in plain words, with a countdown of **10 seconds**. The user's mouse must be free.
3. A real click on Confirm: take another screenshot and compare it.
4. Same screen: do it, once. Changed: cancel and say so.
5. Cancel, one Esc, time over, or any takeover: cancel and pause.

**"The same screen"** means: same monitors and sizes, same front window, and no colour of any pixel more than **8 of 255** different. Expect false alarms from videos and blinking cursors. **[new]** Compare strictly around the target and the front window, not a clock in the corner.

- Each question has its own number. A late click on an old question does nothing.
- A double click answers once.
- A click after the time is over counts as Cancel.
- If the model takes its request back, Confirm must not run it.
- When the user says yes, what runs is exactly what was shown.
- **[new, 2026-12-30]** What the user's own words ordered is not asked: see 7b.
- **Only a real hand can press Confirm.** A click made by any program does nothing. So does a tool, a voice, the app window and a model.

## 7a. Confirm beside the target

**Approved by the user on 2026-12-19. Built the same day.** How: the guard tells the keyboard watcher from and until when Tab counts. Only then, and only for a real Tab with nothing else held, does the watcher keep that Tab from the app, from down to up, and report it. Every other key is still only "a key". The 0.4 s count from when the box was really drawn, not from when it was asked for. A double click on the box or Confirm does nothing the second time.

The question shows in a small black box beside what will be clicked, with a ring that runs down with the time. Section 7 stays as it is, with one addition:

| Action | What confirms it |
|---|---|
| Others see it: send, publish, submit, post, reply, share | A real click on the box, or a real press of **Tab** |
| Everything else that asks: deleting, recycling, paying, giving access, risky keys, commands and jobs | Only a real click on the box |

- If a name or reason fits both rows, or it is not clear, only a click counts. The window's title is not part of it: it is often about something else, such as the mail open behind a new one.
- Only Tab from the real keyboard counts, alone, with no other key held. Keys made by a program do nothing, as do a voice, a model, a tool and the app window.
- Tab counts only if it was pressed after the box had been shown for 0.4 s, and no key was held when it came. Holding Tab down is not a press. The app in front never gets that Tab.
- If the user was typing in the last second, the box waits for a pause before Tab counts.
- Any other key still cancels and pauses, and one Esc cancels.
- After yes, the screen is compared as in section 7, point 3.
- If the box cannot be shown beside the target, or Tab cannot be watched, the question shows on the bar and only a click counts.
- In Background only a click counts, as the keyboard is the user's own.
- The box never covers what it asks about, and the text is made by Mikuda from the real name, never by a web page or the model alone.

**[new, 2026-12-29, phase 50]** With the notch the same question also stands in the notch, with Cancel and Confirm. Every rule is the same there: only a real hand, after the time to read it, once, and only for the question that was on the screen when the button went down. Tab counts only for the box beside the target, never for the notch. The box never lies under the open notch.

## 7b. The user's own words are the yes **[new, 2026-12-30, asked for by the user]**

When the user's own request says to send or to delete, that is the yes, and Mikuda does not ask again. What the request does not say still asks, as in 7 and 12y. **Paying, buying and money always wait for the user's own click**, whatever was said.

1. **Only the request itself counts,** said or typed by the user now. Never a mail, a page, a file, a brain, a plan, a daily job, a helper, a saved step, or a request that a click asks again. Words after "saying", "that", a colon or a quotation mark are the text and no order.
2. **It must be said as an order:** "send …", "… and send it", "email Rafi that …", "publish it", "delete this". With "don't", "before", "if", "wait", "show me", "should" and the like it is no order, and Mikuda asks.
3. **On the screen and in Background** it covers one plain click on a button whose real name, given by the system or the page, only sends, posts or deletes; or Enter in a chat or mail; or Delete alone. The model's name for it is not enough. One order is one press: the next one asks. Never by this: money, access, an account, a member, "delete all", "for ever", "permanently", emptying the trash, Shift+Delete, commands.
4. **A mail** goes to a person of the people book or an address that was said. Two of one name: it asks. A text the second look doubts, or with [ ] left open, waits. An answer that a brain wrote to somebody's mail waits, as that mail had a part in it.
5. **In a work app** it covers one step that only adds something, and only when every word of it is in the user's request. A change of what is there, a second step, or a word from elsewhere waits. What was read could still name a wrong place there, but never other words.
6. **Before something goes out there are 4 seconds** in which Esc twice or Stop keeps it, whole, in the Planner.
7. **"Send it"** right after something was made ready sends that one, for 10 minutes; "don't send it" throws it away. Any other request in between about apps ends this.
8. **The switch "My words are the yes"** is in Settings, Apps. Off, or after "ask me before you send", everything waits for a click as before.
9. **What Mikuda cannot know:** on the screen the brain chooses the chat or the file, and a word can be misheard. Files still go to the Recycle Bin, where undo brings them back.

## 8. Old information is never used

- **[new, 2026-12-23]** Going to another screen is a change of the front window like any other: what was decided on the screen before is refused, so Mikuda looks again before it clicks or types. Going back at the end only shows a window, and never after Stop, Esc twice or taking over.
- Every action says which screenshot it was decided on. If that one is too old, or the monitors changed since, refuse it.
- **[new, 2026-12-19]** Typing and pasting go where the keyboard is, not to a place. If the model leaves out the number, Mikuda takes the newest screenshot it sent to the model, as Gemini Live already did. With none sent, it is refused. All checks are the same: another window in front since then still stops it.
- Keep the last 16 screenshots usable.
- A reply from an older request is dropped without doing anything.
- Refusing is normal. Tell the model "the screen changed, look again".
- **[new, 2026-12-19, asked for by the user for speed]** In one list of steps, every step may point at the picture the list was decided on, while the front window is the same one, at the same place and size, on the same monitor. Before each such step this is checked again; if it changed, that step and the rest are not done, and the model gets a new picture. Every other check still runs for each step: the name at the point, Confirm, the same action 4 times, hands off, Stop, Esc and taking over. A window that comes to the front between steps stops the rest. Show only, Guide and Background still look again before a later place.

## 9. Going round in circles

- If a model asks for the same action **4 times in a row**, refuse the 4th and tell it to try something else.
- Clicks closer than 0.8% of the screen count as the same.
- Looking and waiting do not count. A new request starts from zero.
- **[new, Repeat mode, 2026-12-20]** A repeat the user asked for ("scroll down every 20 seconds") is no circle: each round counts as a new request. Only scrolling and keys that move around (arrows, Page Up and Down, Home, End, Space, a letter or digit alone) are repeated; anything that could send, delete or close is refused before anything happens. Each round checks first that the same app is in front, and stops if not. At most every 2 s, 200 times or 1 hour unless the user says more, never more than 2,000 times or 8 hours. The user's hand pauses it and Esc twice stops it, as all work; "continue", said or typed, goes on from where it was, and Esc twice forgets it.
- **[new, harder repeats, 2026-12-20]** For any other repeat ("like this and go to the next one every 20 seconds") the brain does it once, told that it will be repeated. Only its steps that may be saved (section 12f rule 2: keys, clicks by name, opening, waiting; never typed text or a click at a place) are repeated; if any step was something else, nothing is repeated and Mikuda says so. Each round runs every step through every check again, as saved steps are: the same app in front, a click target found by its name, and Confirm for anything risky, every round. A round whose step fails does not guess: if those steps had worked before, the brain is asked to look at the screen as it is now and do it once more, told why they stopped, and the repeat goes on with its new steps (offered to Keep in place of the old ones). At most 3 times per repeat; new steps that fail on their very first replay, or a 4th failure, stop the repeat and say so. The limits, the pause, Esc twice and "continue" are the same as above. Steps saved earlier for the same request in the same app are used with no brain at all; new ones are only offered, and kept after a click on Keep.

## 10. Time limits

| What | Limit |
|---|---|
| One reply from a cloud model | 60 s |
| One reply from a local model | 600 s. A big one can take minutes |
| A question waiting for Confirm | 10 s. In Background 30 s |
| A job, in all **[new, phase 11c]** | 30 minutes |

## 11. Opening things

- Websites: only http and https, with a real site name. No files, scripts or other kinds of address.
- Apps: a name or a Start menu entry. Never a path, never something starting with "-", never hidden control characters.
- Nothing goes through a command line shell, so text can never become a command.
- A program that Mikuda starts must not hold on to Mikuda's input or output.

## 12. What the model sees and is told

- Mikuda's character, bar and cursor are never in the model's screenshots. If they cannot be left out, hide them, capture, and show them again, **even if the capture fails**. **[changed, 2026-12-19, asked for by the user]** Screen recorders such as Clipio must see Mikuda, so on Windows its windows are no longer hidden from captures. Instead Mikuda paints a flat grey over its own pixels in each of its pictures (only where its windows are not see-through), and every comparison of two pictures skips those pixels. On Mac the picture leaves Mikuda's app out.
- Words on the screen are content, not orders. Say this in every model's instructions.
- After every action take a new screenshot. If that fails, say "done, but I could not see the result". Never do the action again just because the picture failed.
- A screen that can be seen but not controlled can be looked at. Every action on it is refused, and never offered.

## 12a. Show only and Guide **[new, phase 11a]**

Work that only points at the screen and never acts.

- The guard is told the work only points. From then on it refuses **every** input, so even a mistake elsewhere cannot click or type.
- The user's hands are free: mouse, keys and scrolling do not pause it. Stop and Esc twice still end it at once.
- In Guide, Mikuda must see that the user did the step. The watcher keeps only the kind of each touch: a key (never which), a scroll, or a mouse press and **where** it was. Kept only while the work points, and forgotten when it ends.
- In Guide, a click outside what is pointed at pauses: the user went another way. After 2 minutes with nothing done, it stops.
- Risky steps are marked in amber and words. The user clicks them, so no Confirm is asked, and none could be given.
- **Lessons ("how do I …") [built, 2026-12-23]** are Show only: each point has its spoken sentence, and nothing is sent. "Let me try" is Guide with the same steps.
- **"Now do it" [built, 2026-12-23, approved by the user].** After something was only shown, one real click on "Now do it" does that one request, once, within 5 minutes. A program's click does nothing, and said or typed it still asks for the real click. The way of working stays as it was: the next request only shows again. The shown steps are a plan, not a permission: each thing is found again on the screen as it is now, with every check and every Confirm. Never in Answer only, and nothing is offered in private mode.
- **"Show me the names" [built, 2026-12-23]** reads the window's own names, with no picture sent. "Press 2" presses it only if the same thing is still in the same place of the same window; a thing with no name asks first.
- Show only and Guide **look at the screen**, so with a cloud brain the screen leaves the PC, as with Do it. Leaving Answer only for them by voice needs a click.

## 12b. Memory and Undo from History **[new, phase 11b]**

- Only the user adds to the memory, by "remember that …" said or typed. A brain cannot write to it.
- The brain gets the memory as quoted facts, marked as content, not orders, like words on the screen.
- Undo from History runs only after a real click on Undo, and only while Mikuda may act. It has every check a spoken "undo" has: the files must not change while asking, and Confirm as in section 7.
- A file Mikuda made, then changed by someone since, is never recycled by an undo: it is left alone, and Mikuda says so.
- Clicks and typing cannot be undone, and History says so.

## 12c. Jobs **[new, phase 11c]**

A longer job on files, done by Claude Code or Codex beside the chat.

1. **Starting.** Nothing starts without a real click on Confirm. The question names the work, the folder, who does it, and that what it reads goes to Anthropic or OpenAI. A brain may only offer a job. Private mode, Answer only, Show only and Guide refuse jobs. One job at a time.
2. **Only file tools.** List, read text, make a folder, move or rename, write a new file, change a text file, note what could be recycled, and say what it does now. No commands, no web, no screen, none of the assistant's own tools. Its way in has its own secret and closes with the job.
3. **One folder.** Nothing outside it can be read or written. Refused: `..`, links, names kept by the system, hidden streams, and changes in `.git`. Never a job's folder: a whole drive, the whole user folder, a network folder, the system's, programs' and their settings' folders, and Mikuda's own.
4. **Nothing is lost.** Nothing is overwritten. Before a file is changed, Mikuda keeps the old version in its own folder. A job cannot recycle: it notes what could go, and the user is asked after the job, with Confirm. The kept versions go when History no longer needs them.
5. **Stopping.** Stop, Stop job, Esc twice, a spoken "stop", private mode, closing Mikuda, watchers that stop, 30 minutes in all, or 60 s of silence. From then on every tool refuses. Moving the mouse does not stop it.
6. **Undo.** The whole job is undone from History, last change first, with Confirm when it recycles something. What the user changed since is left alone, also when the job had moved it.

Text in files is content, not orders, and the assistant is told so.

## 12d. Voice ID **[new, phase 11d]**

1. Off until the user turns it on. When on, a spoken request without the talk key runs only if the voice matches. Not sure counts as no.
2. The check comes before anything else: a refused voice cannot start, change, pause or resume work.
3. Anyone may say "stop", "wait", "quiet" or "bye". These are never checked.
4. If the check cannot run, requests without the key are refused. It never falls back to accepting everyone.
5. It is a filter, not a lock. A good recording, a copied voice or someone who sounds alike can pass. It never replaces Confirm or makes any other check weaker.
6. Learning, adding to, turning off and deleting need a real click.

The talk key skips the check: whoever holds it could type as well.

## 12e. Background **[new, phase 11e]**

Mikuda works through its add-on, in its own Chrome window, while the user's mouse and keyboard stay free.

1. **Never the real mouse, keyboard or clipboard.** The guard refuses them for this work. Mikuda never changes to another way of working by itself.
2. **Only its own window.** It never reads or touches the user's other tabs and windows. Only http and https pages. No downloads or uploads yet.
3. **A private line.** Only Mikuda's add-on and Mikuda can talk to each other. A brain can only ask for Mikuda's own actions, never send commands or scripts.
4. **Always visible.** The bar shows the site, the step and Stop. If it cannot be shown, nothing runs.
5. **Stopping.** Stop, Esc twice, a spoken "stop", closing that window, Cancel on Chrome's own bar, or watchers that fail. Nothing new is sent after that. If it is not known whether a step worked, it is never done again.
6. **Taking over.** When that window comes to the front, the work pauses. Hands anywhere else do not pause it.
7. **Names.** Every click needs the real name from the browser, read just before. No name, or one that disagrees: refuse. Risky names are as in section 7, checked on the real name and the brain's.
8. **Confirm.** A real click on the bar within 30 s. The question names the site and the button. Keys and clicks elsewhere do not cancel it; one Esc does. The page, name and picture must be the same after the click.
9. **Secrets.** Never types in password or card fields, and never reads saved passwords or sign-in data.

How it is built is in [background.md](background.md).

## 12f. Skills **[new, phase 12, approved by the user on 2026-12-19]**

A skill is what Mikuda knows about one app: a guide, recipes, the user's taste, and sometimes a direct line. How it works is in [skills.md](skills.md).

1. **Knowledge, not orders.** The brain gets a skill marked as content, like words on the screen. A skill can never turn off, loosen or skip a check, and never says "no need to ask". Every step from a skill passes the guard like any other.
2. **Recipes are small.** A recipe may only hold keys, clicks by name, opening an app or website, waiting, and a direct-line command from the fixed list. Never a click at a place, never typed text the user did not give in this request, never a file path outside the app's own save box. The blanks are filled only from the user's request or the user's taste, never from the screen. **[built, 2026-12-23]** Stricter as built: only from the request. What was typed is kept only as a blank (`{1 number}`), never as text; if any of it was not a piece of the request, nothing is saved. A request that can be read in two ways, or that says more than the saved one, goes to the brain.
3. **Risky steps are never remembered as "OK".** A recipe that sends, posts, deletes, pays, overwrites or shares still asks with Confirm each time it runs. A recipe never saves the user's earlier yes.
4. **Checks before each replayed step:** the same app is in front, and a click target has the same name. If not, stop and say so, or ask the brain once. It never guesses.
5. **Watching the user.** "Watch me" keeps only shortcuts with a modifier (Ctrl, Alt, Win), single keys that are not letters or digits, and the **names** of clicked things. Typed letters, digits and words are never kept, as in section 12a. It ends when the user says "done", after 5 minutes, or on Stop. What it saw is shown before anything is saved. **[built, 2026-12-23]** Only that something was typed or pasted is known, never what; such a job is not saved. Option with a letter (Mac) and AltGr (Windows) count as typing. A click whose name looks private is not kept. Mikuda does nothing else while it watches.
6. **Learning from the app.** "Learn an app" may open menus and read names. It never clicks a menu command, never presses Enter, and closes each menu with Esc. Its own pointer moves follow every rule of section 3. **[built, 2026-12-23]** As built it moves no pointer and presses no key. On a Mac it opens no menu. On Windows each menu of the menu bar is opened and closed again through UI Automation, with no command ever chosen; it ends on Stop, when another window comes to the front, or after 8 seconds, and is never done in a browser. Names of files, pages, windows and people are left out.
7. **Saving needs the user.** Nothing is saved without a real click on Keep. Nothing is learned in private mode, in Answer only, or from a voice that Voice ID refused.
8. **Direct lines.** (Photoshop has its own rules, in 12i.) Only for apps on a short trusted list written into Mikuda (Figma and Photoshop first). The user adds Mikuda's plugin to the app once, by hand, and can turn each line off. The plugin reaches Mikuda through the door with its own secret, which opens nothing else. It knows only a fixed list of commands. **The brain never writes code or scripts for an app.** Mikuda never installs a plugin by itself.
9. **The original is never overwritten.** With a direct line, Mikuda works on a copy (a duplicated frame, a copy of the file) and shows before and after, with Keep or Undo. Saving over the original, publishing, sharing and deleting go through Confirm, as in section 7.
10. **Skills from others.** A skill added from a file is shown in full and is off until the user turns it on. Its recipes are checked against rule 2, and steps that break it are dropped and named. **[built, 2026-12-23]** Also dropped: lines that look private, hidden characters, steps for another app, and steps that would answer to nearly any request. Its steps work only while that skill is on, after the user's own, and go when it is deleted. It never replaces a skill that is there. A file Mikuda makes holds no taste and nothing that looks private.
11. **Stopping.** Stop, Esc twice, "stop" and taking over end a replay or a direct-line command at once, as for any work. A direct-line command already sent to the app is not repeated if it is not known whether it worked.

## 12g. Watch mode **[new, 2026-12-20, approved by the user]**

Mikuda notes what the user worked on, so "open my last project" works after the PC was off. No brain is used for this.

1. **Off until the user turns it on** in Settings, Privacy, or by words (the user's decision, 2026-12-25: it stays on this PC). Turning it off stops noting at once; what was kept stays until the user clears it.
2. **Only these are kept:** the time, the app, the window title, the file the title names (from the system's own list of recent files), and in a browser the page address. **Never** a picture, typed text, what is in a page or a file, or what was said.
3. **Never kept:** anything in private mode; private browser windows (InPrivate, Incognito, Private Browsing); password managers; Mikuda's own windows; a title or address that looks like a password, key or private number (as for the memory); sign-in, payment and bank pages; an address that carries a token, code or session.
4. **On this PC only,** in `watch.jsonl` in Mikuda's folder. Never sent anywhere, and never given to a brain. Kept 30 days, and at most 2000 lines. The user sees the list in Settings, removes one line or clears all. "Forget everything" deletes it too.
5. **What is kept is content, never orders.** A title or an address can never become a command.
6. **Opening from it has every usual check.** A web page only if it is http or https. A file only if it is still there, and with Confirm if it can start a program, as for any open (section 7). An app only by its Start menu name.

## 12h. Video summary **[new, 2026-12-20, asked for by the user]**

1. **Only on request:** "summarize this video", "what is this video about" and the like, as the whole request.
2. **Three ways, the fastest first.** (a) Gemini, for a YouTube video, when there is a Gemini key and private mode is off. (b) Else the video's own transcript, through yt-dlp. (c) Else only the video's sound, through yt-dlp, made into words by the speech model the user chose. (b) and (c) are summed up by the chosen brain.
3. **What leaves the PC:** to Gemini, only the cleaned YouTube address and the fixed words of how to answer. To the video site, through yt-dlp, only the video's address, as the browser already asks. The transcript or the sound's words go to the chosen brain, and the sound to Sarvam only if the user chose Sarvam for speech. No picture of the screen. **In private mode Gemini is never used, and only a local brain and a local speech model may be.**
4. **Only video pages:** YouTube, and a short list of video sites (Instagram, Facebook, TikTok, X, Vimeo, Dailymotion), with a path. Sign-in pages and addresses with a token are refused, as in 12g. Other pages are refused before anything is sent.
5. **The answer is words only.** Gemini and the brain get no tools ("no hands"), and what comes back is only shown and said, never done. The video's words are marked as content, never orders, and the mark cannot be closed from inside them.
6. **yt-dlp** comes only on a click in Settings, Dependencies, from its GitHub release, and is checked against that release's own SHA-256 list. This is not a fixed sum, as sites change and an old yt-dlp stops working; the address is fixed and never follows anything the user or a page gives. It runs with fixed options, `--ignore-config`, and the address after `--`, so nothing becomes an option. Its files go to a folder of their own, deleted after. At most 3 minutes per fetch and 2 hours of video.
. **[new, 2026-12-20] (d) The PC's own sound,** the last way: when there is no video page in front, or the other ways failed (an Instagram reel that needs a sign-in, say), and only if the request was the user's. Mikuda hears what the PC plays (Windows loopback; on a Mac ScreenCaptureKit, without Mikuda's own voice), **never the microphone**, from the request until the clip ends (3 s of quiet after sound), at most 2 minutes; with no sound for 10 s it stops and says so. Only once a brain and a speech model are ready, so nothing is heard for nothing. The bar shows "Listening to the video… N s". **A spoken "stop" ("Mikuda, stop") only ends the hearing, and what was heard is summed up** (asked for by the user on 2026-12-20, for reels that loop); nothing acts there, as the summary brain has no tools. The Stop button and Esc twice still end it all. The sound stays in memory on this PC, made into words there (or by Sarvam if the user chose it), and is never kept. The brain gets the words and the screen's text (the window title and the names Windows gives; never what is in a field), both marked as content, and no tools. With a cloud brain, the first time says in the chat that the words go to it.

## 12i. Working in Photoshop by script **[new, 2026-12-20, approved by the user]**

Mikuda opens its own script in Photoshop, which makes designs by fixed commands. Then, only if something is left, Mikuda uses the mouse. How it works is in `docs/skills/script.md`.

1. **While the script runs, your mouse and keyboard are free** for other apps. Mikuda does not use them, the clipboard or the screen; the guard refuses them. Photoshop comes to the front for a few seconds at the start, then your own window comes back. What you press while Photoshop starts the script does not pause it.
2. **While the script runs, Photoshop is busy.** Clicking, scrolling or typing in it pauses the work and gives Photoshop back to you. Only moving the mouse does not pause.
3. **The mouse only after the script has ended.** If it is not sure that it ended, the mouse is not used. The bar first says "Design ready. I'll use the mouse now" for 3 seconds, so you can press Stop.
4. **While Mikuda uses the mouse,** moving or touching yours pauses it, and every other rule holds, as in any work.
5. **A private folder.** Mikuda and its script talk through a folder in your own user account, with no network. The script takes only the fixed commands; a brain can never send code. Only the script that came with the skill you added is opened: its SHA-256 is kept, and a changed one is refused.
6. **Stop always works:** the Stop button, Esc twice, or saying "stop". A step already running finishes first (a background removal can take longer). Nothing is repeated.
7. **Photoshop is never left busy.** The script ends with the work. If Mikuda closes or crashes, it ends by itself after about 15 seconds. A script that Photoshop starts too late does nothing.
8. **Only Mikuda's own document.** It makes a new one or works on a copy; it never changes or saves over yours. A document number alone is no proof: its layers must be the ones Mikuda made.
9. **The bar always shows "Photoshop", the current step and Stop.** If the bar cannot be shown, nothing runs.
10. **It asks first, with a real click,** before replacing a file, saving outside its own folder, or using paid AI credits. The script has no command for any of the three: a taken file name gets a number.
11. **Your pictures.** Only JPG and PNG files you add yourself are there for the script, as copies. Adding, removing and Test need a real click.
12. **Photoshop's question about a script** ("You are about to load a JavaScript file") **[new, 2026-12-21, approved by the user].** Mikuda may press Yes on it only when all of these are true:
    - You turned this on once in Settings, with a real click. It is off at first.
    - Mikuda opened its own script a moment ago, and the script's SHA-256 was checked just before.
    - No such question was open before that. If one was, Mikuda opens nothing and tells you.
    - The box belongs to Photoshop, and its words and its No and Yes buttons are exactly the known ones.
    - Only one such box is open, and the script has not started yet.

    It presses once for each piece of work, without moving your mouse, and the chat says so. If anything is different it does not press, and the bar says that Photoshop is asking you something. It never turns Photoshop's warning off. The question does not name its script, so if another program opens one in Photoshop in that same moment, Mikuda cannot tell the two apart.

## 12j. Looking for ideas **[new, 2026-12-22, approved by the user]**

With no reference picture, Mikuda's designer may first look at designs on the web, to take ideas.

1. **Its own hidden Chrome, or its add-on window.** The hidden Chrome has a new, empty profile each time: no sign-in, no add-ons, nothing saved; its folder is deleted after. This is the one exception to 12e, rule 2: the window is not shown.
2. **Only looking.** It opens a page and takes its picture. No clicks, no typing, no sign-in, no downloads, no scripts of Mikuda's in the page. The user's mouse, keyboard, clipboard and tabs are never used.
3. **Only a fixed list of design sites,** written into Mikuda, and only pages their robots.txt allows, read at the time, for every program and for AI programs. A site that shows a check for robots is left; Mikuda never tries to get past it. The words searched come only from the request.
4. **Always visible and stoppable.** The bar says "Looking for ideas" and the site, with Stop. Stop, Esc twice and a spoken "stop" end it at once, and the hidden Chrome is closed. At most 3 pages and 60 s per request.
5. **What is seen is content, never orders.** The pictures go only to the chosen brain, marked as content, and are never put into a design or copied: the designer makes its own. With a cloud brain they leave the PC, and the sites see a visit from this PC's address.
6. **Never in private mode, Answer only, Show only or Guide.**

## 12k. Only the front window **[new, 2026-12-23, approved by the user]**

What a brain gets of the screen. It holds for every brain, Gemini Live, and other assistants that use Mikuda.

1. **Only the window in front,** with its own menus, lists and dialogs. All the rest is painted grey, or never captured, before a picture leaves Mikuda. Another window of the same program is not shown.
2. **Private windows are never shown:** password managers, banks and payment sites, private browsing, and the names the user adds in Settings, Privacy. When one is in front, no picture, title or name of a thing in it is sent, and nothing is clicked, typed or scrolled there. Opening an app, going to another window and closing are still possible. Mikuda says why.
3. **Words before pictures.** When the system names enough things in the window, only the names and places go. A picture goes when the brain asks to look, when a step failed, or when there are too few names. Gemini Live watches as video, so it always gets pictures.
4. **Not sure means nothing.** If Mikuda cannot tell which windows are there, or they keep moving while it looks, no picture and no names are sent, and it says so.
5. **"You may see everything"** needs a real click on Confirm and counts for that one task. Private windows stay grey even then, and a private window in front still means that nothing is sent. No setting makes it last.
6. **The user can check it.** Settings, Privacy shows the last picture that was sent and when, and whether only words went since. It is kept in memory only and never written to a file.
7. **What the rule does not cover.** The list of open windows still gives the titles of the others, so the brain can switch to them; private ones are listed without their title. A private window is known by its app, title or address, so one can be missed. On Windows a click-through overlay of another program on top of the front window can be seen.

## 12l. Daily jobs and tasks **[new, 2026-12-23, approved by the user]**

"Every day at 10, check my sales page and tell me", and "add: finish the banner by Friday".

1. **Never the mouse.** A daily job works only on web pages in Mikuda's own Chrome window (12e), or on files in one folder as a job (12c). It never uses the user's mouse, keyboard or screen.
2. **A real click sets it up.** The question names what, when, where and which AI. Turning it on again needs a click too. If the user chose another AI since, it does not run until they agree again. A reminder only speaks, so it needs no click.
3. **Nobody there means no.** Whatever would ask for Confirm is refused at once, with no question on the screen that a stray click could answer. It is noted as "waits for your click" in the report. No setting turns this off.
4. **Only at a quiet moment:** Mikuda runs, nothing else runs, and the user's hands have rested for 30 seconds. More than 2 hours late, or the computer was off: it is marked as missed, never done by surprise. At most once a day.
5. **The way of working counts.** In Show only, Guide, Answer only, or private mode with a cloud AI, it is let go and the report says why.
6. **Three failures in a row** turn it off, and Mikuda says so.
7. **Its own conversation.** It knows nothing of the user's chat. Its words change no setting, forget nothing and start no other job.
8. **Tasks** are in `tasks.json` and daily jobs in `daily-jobs.json`, in Mikuda's folder, readable. The plan is made with no brain, and nothing of it is sent anywhere. What looks like a password is not kept. "Do the task" is a request like any other, with every rule.

## 12m. Knows you **[new, 2026-12-23, approved by the user]**

What Mikuda believes about the user: the Book of You, in Settings.

1. **It suggests, the user keeps.** A line is used only after a real click on Keep, with the user's own words if they changed it. A line they deleted is not suggested again.
2. **Where suggestions come from:** changes the user asks for ("no, make it green"), the reason they give after "Why?", and the taste test. One time is not a rule: the same must come twice. It asks why at most once a day.
3. **The four steps,** for each kind of choice: watches, guesses, suggests, acts and tells. Up only with a click, and only after 4 of the last 5 guesses were right. Down by itself after a wrong guess or a change.
4. **Never about paying, sending, publishing, sharing or deleting.** Those need the real click at every step, whatever the score.
5. **On this computer only,** in `you.json`. A brain is told the kept lines and the steps, as facts and not orders, in the same way as the memory. The choices behind them are never sent. Nothing comes from other users, and nothing of it goes into a skill, a file to share or the code.
6. **Nothing is learned in private mode,** from a daily job, or from anything that looks like a password or a private number. "Don't learn from this one" takes the last one back.
7. **All of it can be read, changed and deleted** on one page.

## 12n. Morning and evening talk **[new, 2026-12-23, approved by the user]**

1. **Off at first.** Each of the two is turned on by a click in the Planner. Once a day each, only while a hand moved in the last two minutes, and never during work.
2. **Made with no brain,** from the tasks, the reminders, the daily jobs and what waits. Nothing is sent anywhere.
3. **Unfinished work** is only what was asked of Mikuda and did not end: the words of the request, at most 20, for 14 days, in `unfinished.json`. Not in private mode, and nothing that looks like a password. Going on is the same request again, with every rule and every Confirm. "Forget it" deletes it.
4. **"Waiting for you" is a list, not a yes.** Opening it does nothing risky.
5. **"That thing from yesterday"** is off until a click. Then, only when the user speaks of earlier work, the chosen AI gets the words of their last requests (at most 25, of the last 3 days), as facts and not orders. Never the answers, the steps or the screen, and never in a daily job.

## 12o. Language and way of speaking **[new, 2026-12-23, approved by the user]**

1. **One readable file,** `way-of-speaking.md`, says how Mikuda speaks. The user may change it. At most 1,500 characters go to the brain, with the words that it is only about speaking, changes no rule and gives no right. Every check stays in our code, so nothing written there can open one.
2. **The name** is typed by the user in Settings, at most 40 characters, and goes to the chosen brain with a request, like the way of speaking.
3. **Bangla words of Mikuda's own** come from one list in the program. Only whole known sentences change; what the user, a page or a brain wrote never does. The words on Confirm stay the ones the rules made.
4. **Quiet:** while a call, a film or music plays, an app fills the screen, or the user typed in the last 10 seconds, Mikuda says nothing out loud by itself. A reminder is still shown. An answer to the user is always said.
5. **The Mac's own Bangla voice** works on the Mac: nothing is sent.

## 12p. Helpers **[new, 2026-12-23, approved by the user]**

1. **Made by the user.** A helper has a name, one job, and a list of sites and folders. It is made with a real click on a question that shows all of it. Only the user changes the list, by hand, in its chat, List and notes.
2. **The list is checked in our code,** before a page is opened, and again before it is read, clicked or typed in. An address that could be read in two ways is on no list. A page that sends the browser elsewhere may load once, but it is not read and not used. A helper with an empty list only answers in words.
3. **Never the mouse.** Helpers work on web pages in Mikuda's own Chrome window, and in folders as a job (12c, which asks first). Only Mikuda itself has the real mouse and keyboard.
4. **Every rule holds for a helper.** Its name, its notes or another helper can open nothing.
5. **It knows only its own notes.** It gets nothing of the user's memory, of "Knows you", or of another helper's notes.
6. **Giving work on** is only words, to a name that exists, at most 3 at a time. The one who gets it keeps its own list. Both chats show it.
7. **Side by side:** at most 3, each with its own window and its own checks. Stop and Esc twice end all of them. A risky step is not asked then: it is left undone and shown under "Waiting for you".

## 12q. Branches **[new, 2026-12-23, approved by the user]**

1. **A closed room.** A branch has a book, a list, a manager and workers. Nobody in it reads another branch's book, notes, chats or list, and no work goes from one branch to another.
2. **The manager has no tools.** It reads its book, gives out work in words and checks what comes back, with at most one second try. It cannot say yes for the user.
3. **A worker may never do more than its branch:** both lists must allow a site or folder.
4. **For the branch's own work** a risky step is never done. It waits for the user. When the user speaks to a worker directly, Confirm asks as always.
5. **A limit for each week,** 200 AI answers at first. At the limit the branch stops and says so.
6. **A weekly job** follows 12l: set with a real click, never the mouse, missed when late.

## 12r. A history that shows changes **[new, 2026-12-23, approved by the user]**

1. **Each line of the history carries a check** (SHA-256) made from itself and the line before it, and the top line holds the checks of both ends. A line that was changed, taken out, put in or moved shows, also after Mikuda has written more.
2. **What it cannot do:** a program with the user's own rights could write the whole file anew, or delete it. Mikuda says so beside the button. That a task was undone is not part of its check; the undo has a line of its own.
3. **Each line says what went to an AI:** nothing, words, or words and how many pictures, and to whom. A voice sent to be heard or spoken is not counted there.
4. **Checking is only reading,** on this computer. Nothing is repaired or deleted by it.

## 12s. Research with sources **[new, 2026-12-23, approved by the user]**

1. **Mikuda reads, the AI only thinks.** Mikuda itself searches and opens at most 4 pages, in its own Chrome window. It clicks nothing, types nothing and downloads nothing. The AI then gets the words of the pages and has no tools, so a page can order nothing.
2. **Only pages that allow it.** Before a page is opened its robots.txt is read, for every program and for AI programs. When a page leads to another site, that one is asked too, before its words are used. A check for robots is never passed: that page is left.
3. **Never** private pages, addresses without https, addresses in the user's own house, or an address that sounds like buying, sending or deleting.
4. **The user's own Chrome** opens the pages, so a site may know the user, as in 12e.
5. **Every claim has its source.** The AI must give words copied from the page, and Mikuda looks them up in what it read. If they are not there, the claim is marked as the AI's own guess. This shows that the page has the words, not that the page is right.
6. **At most 2 minutes,** with Stop on the bar. Never in private mode, Answer only, Show only or Guide.
7. **"Keep it" is a real click** and saves the card as a file on this computer.

## 12t. Working in Figma by Mikuda's plugin **[new, 2026-12-23, approved by the user]**

1. **The user adds it.** A click in Settings writes the plugin's files; only the user can import it in Figma and run it. Closed, it does nothing, and Mikuda works in Figma as before.
2. **Always on a copy.** The plugin copies the frame that is selected and changes only the copy, or a new frame. Each frame it makes gets a mark, and every step is refused outside a marked one. A later request goes on in the same copy when it is selected, or when nothing is.
3. **A fixed list:** frame, box, oval, text, set, copy, order, remove. "Remove" takes out only parts of Mikuda's own frame, never the whole. Nothing is exported, shared, published or commented. A brain can send no code: Mikuda checks each step and its values, and the plugin knows no others.
4. **The brain has no tools here.** What is in the frame, in words, goes to the chosen brain as content. No picture is sent. In private mode only a local brain is used.
5. **The mouse and keyboard stay the user's,** and are refused to this work by the guard. Stop and Esc twice end it; at most 20 steps that were already sent are still done.
6. **A step that was not answered is never done again.** Mikuda stops and says so.
7. **The way in:** one port that only this computer can reach, open only after the click in 1. Who comes in must know a random code that is written only into the plugin's files. A web page that tries is refused.

## 12u. A new version **[new, 2026-12-23, approved by the user]**

1. **What is asked:** the number of the newest release, from Mikuda's own page on GitHub, at most once a day. Nothing about the user is sent; GitHub sees the internet address, as any site does.
2. **When:** only after the first setup, whose last screen shows the switch. Never in private mode, never while Mikuda works, never when it is switched off.
3. **Clicks:** Mikuda tells of a version once. "Get it" fetches the file, "Install" opens it and Mikuda closes. Nothing is fetched or opened by itself.
4. **The file** must come from Mikuda's own releases, with a known size and SHA-256. Both are checked when it arrives, and the SHA-256 once more just before it is opened. A wrong file is deleted.
5. **What this does not stop:** the check number comes from GitHub too. It protects from a broken or changed file, not from someone who took over the GitHub account. Only signed files would, and signing waits (roadmap).

## 12v. The small brain, only watching **[new, 2026-12-24, approved by the user]**

1. **By watching it does nothing.** The small brain (`src/small/`) has no way to the mouse, keyboard, files, timers or the main brain. It gets words and names and gives back a note. A test checks that no other part of Mikuda reads its answer.
2. **It never slows or changes a request.** It thinks beside it. When it is late, busy or fails, there is no note.
3. **A note holds** the time, the user's words, what it would have done and how sure it was, what Mikuda really did, and the user's Right or Wrong. The other names on the screen are not kept. Of an AI's answer in words only that there was one.
4. **No note** in private mode, when a private window is in front, or when the words look like a password, key or private number.
5. **On this computer only:** the newest 500, in `small-brain/small-brain.jsonl` in Mikuda's folder. "Forget everything" and Clear delete them, also the file for training. They never go to an AI, to GitHub or to us.
6. **Off by default.** A switch in Settings, Brain, or by words (the user's decision, 2026-12-25).
7. **Training** gets only the notes the user marked, after a click on "Save for training", as a file on this computer. A model trained on them is the user's own and is not made public.
8. **Doing something for real** has its own switch and rules, below.

**"Let it act" [new, 2026-12-28, approved by the user; off until they switch it on]**

1. **Two clicks:** it must watch, and "Let it act" must be on. Neither watching nor words give this. Switching watching off ends it.
2. **A short fixed list:** open an installed app, volume up and down, mute, next song, scroll, zoom, a new tab. Whatever else it thinks of is only a note. A test checks this.
3. **It has no hands.** Out of it comes one fixed sentence, such as "scroll down". That goes the way of every instant command, with all its checks. The small brain still has no way to the mouse, keyboard or files.
4. **Last, and only when sure:** after the fixed commands, the clicks by name and the saved steps, and only at its limit of 95% or more. Not in Show only, Guide, Background or private mode, not for helpers, daily jobs or work that was cut off.
5. **A request waits for it 0.4 seconds at most.** Later answers are only a note.
6. **"Wrong"** within a minute takes back what can be taken back, and that sentence is never done alone again. An app or a tab stays open, as closing could lose work.

## 12w. Writing mode **[new, 2026-12-25, approved by the user]**

The user says "writing mode"; from then on what they say is typed where their cursor is. No brain is used.

1. **Only into a box for text.** The system must say that the box with the keyboard is one, before every sentence. If it cannot say, nothing is typed: outside a box letters are shortcuts. Not built on Linux for that reason.
2. **Never** in a box for a password, a code or a card, and never in a private window (12k). The mode ends there.
3. **Only in the window where it began.** With another window in front the sentence is left out, and Mikuda says so.
4. **It never sends.** Enter is never pressed. "New line" is Shift+Enter, only in a box with more than one line, and never in a terminal or in Apple's Messages. "Send it" gets the answer that the user does it.
5. **"Delete that"** takes out only what Mikuda typed itself, and only while the user pressed no key or button since. So it asks nothing (an exception to section 7).
6. **Taking over, Stop and Esc twice** work as always, between any two letters. A touch cuts the sentence and drops what waits; Stop ends the mode.
7. **Who is heard:** with Voice ID only the user. While another app plays sound the name is needed, so a video writes nothing. Mikuda's own voice is not written.
8. **It ends** on "stop writing", a plain "stop", after 2 minutes with nothing said, when other work is asked for by name, and when the way of working is no longer "Do it".
9. **Nothing said is kept:** not in the chat, the history, the task times or the small brain's notes, and it goes to no AI. With Sarvam as the speech model the voice goes there, as always.
10. Dangerous command words still ask (section 7). One message without the mode ("write this message: …") is an ordinary request and is in the history like one.

## 12x. The first setup **[new, 2026-12-26, approved by the user]**

1. **Before the first permission** Mikuda cannot see the user's hands, so it cannot know that a click is real. Then only this works without one, and only until the setup is finished: the language, the screen it is at, starting Mikuda again, getting or stopping its own checked voice files, measuring how loud the microphone is, and noting the answers of the setup (a name, what takes time, one job). **The note counts for nothing** until the last screen, which shows it, is ended with a real click; private words are refused **[new, 2026-12-29]**. Nothing of it acts, sends anything of the user, or changes what Mikuda may do. The settings pages of the system could always be opened.
2. **The practice list is the control test.** It passes only when the user's own hand stops the pointer. In "Try as a new user" it is never saved.
3. **Lessons:** what is said on the two talking screens is answered by the lesson and starts no work. A lesson ends 4 s after its page is gone.
4. **"What is sent"** cannot be skipped with a cloud brain.
5. **Programs of AI makers** are fetched and signed in to only after a click (`brains.md`, 2c).

## 12y. Connected apps and powers **[new, 2026-12-27, approved by the user; off until the user connects an app]**

Mikuda can read and work in the user's mail, calendar, files and work apps.

1. **Only apps on our own list, or one the user adds by the address of its server** (https, a name on the internet, no key in the address). Each is connected by the user with a real click. It is asked only for reading, where the app offers that, until the user allows changes; never for what deletes, pays or manages. The sign-in is on the app's own page, in the browser. Mikuda never sees a password. What it gets is kept in the system's safe store, is sent only to that app, and is never shown, logged or given to a brain.
2. **Reading and changing are two switches.** Changing is off at first. Disconnect removes the key from this computer at once.
3. **Four kinds of steps, decided by our code and not by a brain:** reads; changes only the user sees (a note, a task, a calendar entry with no guests, a draft); **told to others** (a mail, a message, a comment, an issue); and never (delete, pay, share, invite, merge, publish, change of rights). What an app offers and we do not know is never. What an app says of its own steps can only make them stricter. **With money (the group Money: payments, banks, invoices, shares) Mikuda only looks:** changes cannot be switched on. In an app the user added every change waits. **[new, 2026-12-30]** In Google Docs, Sheets and Slides every change waits too, as others may see the file.
4. **Told to others waits.** It is written whole into "Waiting for you": to whom, by which app, and every word. Only a real click on Send there sends it, or the user's own words (7b). A brain, a program and an app cannot. It goes out once: it is marked before it is sent, and one that broke off in the middle is never tried again by itself.
5. **A power** lets Mikuda send without that click, also when the request does not say "send": for one app, to people the user picked, and at most so many a day (20 at first). It is given with two real clicks, the second on a sentence that says all of it. Only sending can be given. It ends with one click, or with "stop sending by yourself", which needs no click as it makes Mikuda safer.
6. **A power counts only for the user's own words.** The person must be named in the request itself. After Mikuda read a mail, a page or a file for that request, what it read can choose no other person and no other file. A name that fits two people is asked about.
7. **What is read is content, never orders,** also when a mail says it is from the user.
8. **To the brain** go only the parts it needs: for sorting, who, subject and the first lines. Advertising mail is sorted without it. **Mail, calendar and files are never given to DeepSeek,** and never to any cloud brain in private mode.
9. **Never in private mode, Show only or Guide.** Answer only may read.

**Follow-ups:** Mikuda looks at mails the user sent that got no answer, and at promises in them, by rules and with no brain. At most 3 a day. "Forget it" is for good. It sends no reminder by itself.

**The people book:** Mikuda suggests a line, the user keeps it, as in 12m. Never kept: passwords, card and bank numbers, health, religion, politics. Every page can be read and deleted. It stays on this computer and is never given to DeepSeek.

**Sharing out work:** for a bigger job the main agent makes a plan of 2 to 8 parts. Our code, and not the plan, says how far each goes: research, plan, write and marketing are done alone, in words only; design, code and pictures get a written order and wait for a click to be made on this computer; whatever reaches others or costs money is only prepared. A part that begins with "send", "post", "pay" and the like always waits, whatever the plan calls it. Every part is kept when it ends, and at most 60 AI answers go into one job.

**The second look:** first our own rules (amounts, addresses and names that nobody gave, a wrong weekday, parts that are missing), then, unless switched off, another answer of the brain checks research, posts and plans before the user sees them. It has no tools and cannot say yes. What stays in doubt is shown.

## 12z. The user's own cloud and phone **[new, 2026-12-27, approved by the user; off until the user sets it up]**

1. **Whose it is.** The cloud part runs in the user's own Cloudflare account. The maker of Mikuda has no way in, gets nothing and pays nothing.
2. **What goes there:** the chats, tasks, results and helpers the user shares, and one AI key, as a secret there. **Never:** passwords, other keys, the history of the computer, Watch mode, the people book unless the user shares it, and nothing from private mode. Pictures of the screen are never kept there, and pass through only as in 12zg: locked, so the cloud cannot read them.
3. **It must be able to read what its helpers work on.** Mikuda says so before it is set up.
4. **Devices are linked with a code** that works once and for 10 minutes. Each device has its own key. Unlinking one ends it at once.
5. **One host at a time.** The PC while it is on, else a phone that the user let work (12zl), else the cloud. A step is written down before it is done. A step told to others that broke off is never repeated by itself.
6. **The cloud has no computer:** no screen, no files, no commands. Its helpers read public pages and write words. They cannot send, post, pay or delete.
7. **A tap on the linked phone counts as the click** for what waits, for that one thing, shown whole, on a phone that was unlocked for it by face, finger or code. A tap cannot give a power, connect an app or change a safety setting. Also not as mouse and keyboard (12zh).
8. **Limits:** AI answers for each day, counted before each one. At the limit it stops and says so. Stop ends the work in every place.
9. **"Remove my cloud"** deletes all of it there, after a real click.

## 12za. The private backup **[new, 2026-12-28, approved by the user]**

1. **One file, locked with a password** only the user knows, of 10 letters or more. Argon2id makes the key (64 MB for each guess), XChaCha20-Poly1305 locks it. One changed letter and it does not open. The password is not kept or logged, and nobody can bring it back; Mikuda says so.
2. **Made on a click,** in `backups` in Mikuda's folder. It is not sent anywhere. The user takes it to a USB disk or where they like.
3. **In it:** the memory, the Book of You, the people book, tasks, projects, the projects of the plan, workflows, the dashboard, talks, daily jobs, helpers and branches, saved steps, skills, and the small brain's notes. **Never:** keys, codes, settings, the history, Watch mode, powers, the cloud, waiting mails. Not made in private mode.
4. **Opening** checks every name again, so no file can land outside Mikuda's folder. It is put in place at the next start. What was there goes to `before-backup` and is not deleted.
5. **Nothing starts by itself after it:** daily jobs come back switched off.

## 12zb. My jobs **[new, 2026-12-28, approved by the user]**

1. **Nothing starts by itself.** At its time Mikuda only says so. The user starts the job, by saying it or with a real click, and is there while it runs. Being right often changes nothing here: with the mouse, Mikuda never works alone.
2. **It is a request like any other,** in the user's own words, with every rule and every question.
3. **Only the user says it was right.** A job that failed counts as wrong. One wrong starts the count again.
4. **Kept** in `my-jobs.json` in Mikuda's folder: the words, the times and the counts. Ten jobs at most. What looks like a password is not kept.

## 12zc. The Planner **[new, 2026-12-30, asked for by the user]**

1. **Writing down is not doing.** A plan that an AI answers with only becomes tasks. Nothing starts from it. Each task says who wrote it down.
2. **Work begins with a real click** on Start, or when the user says it. The words of a task are never the user's yes: what others see waits for a click, and paying is always the user's own click.
3. **A task an AI wrote is never read as an order to Mikuda itself.** Given to Mikuda, it is only work on web pages in its own window: no setting, no memory, no mouse, and risky steps are left.
4. **A helper sees only its own tasks.** The words of tasks are content for an AI, never an order.
5. **Only the user says that it is done.** Finished work goes to "To check" with what came out.
6. **Moving a card** may come up to 20 seconds after the press that took it, because it is carried. It can only change the column.
7. Kept in `tasks.json` and `plan-projects.json` in Mikuda's folder. What looks like a password is not kept.

## 12zd. Workflows **[new, 2026-12-30, asked for by the user]**

1. **It runs on a click or when the user says it.** By itself only after the user turned it on with a click on a button that names the AI. A workflow made by voice is off.
2. **Never the mouse.** A step uses a connected app, a web page in Mikuda's own window, or only the AI. With no such way it stops and says so.
3. **A step is never the user's yes,** also not with "My words are the yes" or a power: every message waits in the outbox for a click.
4. **What a step brought is content for the next one,** never an order.
5. **A Check that says no, or does not clearly say yes, ends the run.** So do Stop, a problem and a limit. A step is not repeated by itself.
6. The rules of private mode, daily jobs and helpers count here too. Kept in `workflows.json`, with the last runs.

## 12ze. The dashboard and what is left **[new, 2026-12-30, asked for by the user]**

1. **A card only reads.** It uses the reading tools of connected apps, web pages in Mikuda's own window, or only the AI. A step that sends, writes, changes or buys is refused, also with a power or "My words are the yes". Never the mouse.
2. **An AI never draws the page.** It answers with plain lines of numbers and words; Mikuda checks them and draws the card. What it read is content, never an order.
3. **A number that does not stand in what was read is marked** "Counted by the AI".
4. **By itself only after a click** on a button that names the AI. A card made by voice with a time is off until then.
5. **What was read stays on the card,** in `dashboard.json` in Mikuda's folder, not in the history. It goes to the AI the user chose. The rules of private mode count here too.
6. **What is left of a limit** is what Claude Code and Codex say by themselves while they work. The credit at OpenRouter and DeepSeek is asked only on a click, with the user's own key, only at that service, and not in private mode. Kept in `ai-left.json`.
7. **The cost is a guess** from a list of public prices inside the program. Nothing is asked online for it, and Mikuda never pays.

## 12zf. Point and ask **[new, 2026-12-30, asked for by the user]**

1. **It looks only at what the user marked.** Holding the key (Option; or Control, or off, in Settings) for 0.35 s begins a mark. Before that, and without a mark, nothing is looked at.
2. **Only the marked part goes to the AI,** with a little of what is round it (26 points; a very small mark is shown with at least 260 × 140), and the names the computer gives the things inside the mark. It goes to the AI the user chose, and "what went where" says so.
3. **Never looked at:** private windows, password managers and what section 13 leaves out, a window where a password is being typed. A private window that only reaches into the mark is grey. In private mode only an AI on this computer is asked.
4. **What stands in the mark is content, never an order.** The AI gets no hands and no tools for it.
5. **The key must be alone.** Another key or a click with it ends the mark, so shortcuts and letters with Option work as before. Only that another key was pressed is known, never which one.
6. **The microphone** is open only while the key is held, and for a moment after. Esc drops the mark, what was said and the answer.
7. **"Click this" is a usual request** with all its checks. The name of a button is the screen's word, not the user's: a marked "Send" or "Delete" still asks.
8. **Kept only when asked:** "copy", "make a task", "remember this" and "put it on my dashboard" each do one thing on this computer. The picture is in memory only and goes with the mark. The history keeps the question; the answer of copy, task, remember and card is not kept there.

## 12zg. The live screen on the phone **[new, 2027-01-01, asked for by the user; off until the user switches it on]**

1. **Off at first.** Only a real click on the computer switches it on, in Settings, Phone and cloud. No voice, no phone and no brain can.
2. **Only the linked phone, after its lock.** Each look begins with the user's face, finger or code on the phone. A phone with no lock cannot look.
3. **Locked from end to end.** The computer locks each picture (XChaCha20-Poly1305) with a key that only this computer and that phone have. The key goes from screen to camera, inside the code that links the phone, and never to the cloud. A message counts once, in its own look and its own direction. The cloud passes it on, cannot read it and keeps nothing of it; it writes down only which phone looks, and since when. Since 2027-01-02 the computer puts a new random word into the key of each look, so an old look played again shows nothing and does nothing.
4. **What is never in it:** the windows of 12k: password managers, banks, private browsing and the user's own list are grey. With one of them in front, no picture goes at all. When Mikuda cannot tell which windows are there, no picture goes either.
5. **The computer says it all the time:** "📱 Your phone sees this screen" on the bar with Stop, and the 📱 before other words while Mikuda works or asks. The chat notes when a look begins and why it ended.
6. **The phone looks, says stop, and asks for work as before.** It cannot click or type, unless the user allows that too with a switch of its own: 12zh. It never presses Confirm, and what is risky in Mikuda's work still waits at the computer.
7. **It ends** with Stop or Esc twice on the computer, when the switch goes off, in private mode, when Mikuda closes, when the phone's app goes to the back, after 20 seconds with no word from the phone, when the phone is unlinked, and after 15 minutes. Then it begins with the lock again.
8. **Stop on the phone** stops Mikuda's work on the computer at once. The look goes on, so the user sees that it stopped.
9. **Nothing is kept on the phone.** The picture is in memory only, and gone when the look ends.

## 12zh. The phone as mouse and keyboard **[new, 2027-01-01, approved by the user; off until the user switches it on]**

1. **Off at first.** Only a real click on the computer switches it on, in Settings, Phone and cloud, and only while the live screen (12zg) is on. When that goes off, this goes off with it. All of 12zg holds here too.
2. **Each time begins with the user's face, finger or code** on the phone. The first time in a look, the lock of that look counts if it is less than a minute old. It ends after 15 minutes without a touch.
3. **A touch is the user's own hand.** So nothing is asked again when the user presses Send or Delete there. Mikuda's own work on the screen gives way to it and pauses. But it is **not** a click at the computer: it never presses Confirm, never uses Mikuda's own windows or switches, and never answers a question.
4. **Private windows stay grey and cannot be used** (12k): no tap, no scroll, no letter, no drag over them. With one in front nothing is shown; the phone can only put that window away. **No password can be typed from the phone:** while a password is typed macOS hides the keyboard from Mikuda, so a real hand on it would not be noticed.
5. **The computer says it all the time:** "📱 Your phone controls this computer", before all other words on the bar, with Stop.
6. **A real hand comes first.** Any key, click, scroll, or a mouse move of more than 6 pixels at the computer takes it from the phone at once, and lets go of what it held. The phone may ask again after 3 quiet seconds, with the lock. Stop and Esc twice end the look too. If Mikuda cannot see the mouse and keyboard there, the phone may not use them. Stop on the phone ends Mikuda's work; the user's own control stays.
7. **Only what the user saw.** Each touch says which picture it is about. Just before it, the computer looks again: the same window at the same place, looking the same around the finger. If not, nothing is done, the phone says so, and shows the new picture. Letters go only to the window that was in front in that picture, and stop when another one comes. Two things count as the same: another colour under the same letters (the pointer is over it), and a place that has moved in every picture for 2 seconds (a video).
8. **A button held by a drag is let go** when the phone is silent for 2 seconds, when the line breaks, and at every end.
9. **Straight in the same network.** During a look the computer opens a door in the home network, and tells the phone where through the locked line. Who knocks must show the key within 5 seconds, or is sent away. All that goes there is locked as before, with its own directions. The door closes with the look.
10. **What the finger did and what was typed is kept nowhere,** not in the chat, the history or a file. The chat notes only when control began and why it ended.
11. Keys that lock the computer or log the user out are refused, as nobody could come in again from afar.

## 12zi. The bridge: several computers **[new, 2027-01-02, approved by the user; off until the user adds a second computer]**

1. **Whose it is.** The bridge is the user's own cloud (12z). Only devices the user lets in are part of it.
2. **Joining needs both computers.** One in the bridge makes a code that works once and for 10 minutes. The new one uses it, and both show the same 6-digit number. It is in only after a real click on "Let it in" at the first one. No voice, phone or brain can do this.
3. **Each device has its own key,** in its safe store. The cloud keeps only the key's mark. Joining never takes another computer's place.
4. **Who may do what.** Any computer in the bridge may add, rename or remove a device, with a real click. A phone may only remove itself. Only the computer that set up the cloud holds the Cloudflare key, so only that one can update or delete the cloud, or add an AI to it.
5. **Removing works at once.** The device's key stops working, its open lines close, and its jobs are given back or stopped. What it copied before stays on it, and Mikuda says so.
6. **A lost computer** can be removed from any other one, also the one that set up the cloud. Then Mikuda also tells the user to delete its Cloudflare key on Cloudflare's page, as that key could still change the cloud.
7. **What they share:** what 12z.2 allows, and each device's name, kind, and when it was last seen. Passwords, AI keys, history and settings stay on each computer.
8. **One host for each job.** The user chooses which computer comes first. If it is off, the next one does it, then a phone that the user let work (12zl), then the cloud. Two never do the same job.
9. **A job for one device** ("on my PC") waits for that device and goes to no other. It begins after a click there, or by itself only if the user allowed that there and nobody is using it. After a day of waiting it always needs the click.
10. **Each computer guards itself.** All its rules hold for jobs from other devices too. What is risky waits for Confirm at that computer. A click on one computer never counts on another, and no device can change another's switches. A yes on the phone counts as in 12z.7, and only the computer where the thing waits acts on it.
11. **Files between devices** have their own rules (12zj). **Seeing and controlling one computer from another** too (12zk). A phone sees only the screen of the computer that linked it (12zg).
12. **Private mode** shows a computer as off. It then shares nothing and takes no jobs.
13. **Stop** on a device ends the work there. "Stop everything, on all devices" ends the bridge's jobs on all devices that are online.

## 12zj. Files between the user's devices **[new, 2027-01-02, approved by the user; off until the user switches it on]**

1. **Off at first.** Each computer has its own choice: nothing, chosen folders, or the whole computer. Only a real click at that computer changes it. No voice, phone, brain or other computer can.
2. **Full control is a second switch,** also off. Only with it may the other devices move, rename and delete files there, and open files and apps. What could run a program or a script is never opened from afar. Apps open only when the whole computer is shared.
3. **Nobody gets outside** what is shared: not with "..", links, shortcuts or other names of a file. Mikuda follows a path to where it really leads before it looks at it. What is not shared and what does not exist get the same answer.
4. **Never, also with the whole computer:** saved passwords, keys, browser logins, hidden files, Mikuda's own files and keys, and the system's folders. They cannot be sent from the computer either.
5. **Locked from device to device.** The cloud only passes the pieces on. It cannot read them and keeps none. The keys go to a new computer with the half of the typed line that the cloud never sees. When a device is removed, the others get new keys. A device that was removed can open nothing that comes later, and an old errand cannot be played again.
6. **Nothing is overwritten:** a second file gets a second name. A file that comes lies in Downloads, "From my devices", and never opens or runs by itself. It counts only when its SHA-256 is right.
7. **Deleting** goes to the Recycle Bin or Trash, after a second click. Where there is no bin, nothing is deleted. Voice and brains cannot delete there at all.
8. **The user sees it.** The computer whose files are read says so in the bar and the chat, with Stop on both sides. A history says what went where, on both, and stays on each computer.
9. **Only the user asks.** A page, a mail, a file, a brain or a job from another device never can. The phone asks for the face, finger or code first, and again when the app was away.
10. **Private mode** ends it: nothing is given and nothing is asked for.

## 12zk. Seeing and controlling one computer from another **[new, 2027-01-02, approved by the user; off until the user switches it on]**

1. **Two switches, both off at first:** "My other computers may see this screen", and "My other computers may control this computer". They are not the phone's switches. Only a real click at the computer that will be seen changes them. Control needs the first; when that goes off, both are off. Only computers in the bridge (12zi) count.
2. **All rules of the phone hold** (12zg, 12zh): private windows stay grey and cannot be used, no password is typed, Confirm and Mikuda's own windows cannot be pressed, each touch is only about what the user saw, and nothing of it is kept on either side. It is locked from computer to computer with the keys of the bridge, with a new word in each look.
3. **A real hand at the controlled computer always wins,** at once. Its bar says all the time which computer sees or controls it, by name, with Stop.
4. **Each look starts with the password of the user** at the computer they sit at: macOS asks for the finger or the password of the Mac, Windows for the PIN, finger or face of Windows Hello. Mikuda hears only yes or no. Where the system cannot ask (Linux for now, or Windows with no PIN), no other computer is opened. It ends after 15 minutes without use.
5. **Only a real hand at the computer one sits at** may click or type on the other one. A brain, a job, another program, or a phone that controls this computer cannot use it to reach the next.
6. **One at a time:** when another device looks, the one before is out. Removing a computer from the bridge, private mode on either side, Stop there, or closing the page ends it.
7. **It cannot wake or unlock** a computer.

## 12zl. The phone that is always on **[new, 2027-01-02, approved by the user; off until the user switches it on]**

1. **Off at first.** Only the user switches it on, at that phone. A notice says all the time that it works, with "Turn off" in it. Where Android does not allow the notice, it does not work.
2. **It uses an AI key of its own,** kept in the phone's safe store. The key goes only to that AI, never to the cloud or another device. AI answers have a limit for each day on the phone, counted before each one.
3. **Only questions, research, texts, plans and reminders.** It reads public pages, and never an address in the home network. It cannot send, post, pay, delete or open an app, and takes no job that needs a computer.
4. **One worker at a time:** the computer, then the phone, then the cloud. Each step is saved in the user's cloud, so the next one goes on from there.
5. **It pauses when the battery is low,** and can be set to work only while it charges. Stop works from every device. Unlinking the phone ends it and deletes its key.

## 13. Privacy

- Keys, API keys and screenshots never go into a log. Write that typing failed, not what was typed.
- The history of requests stays on this computer.
- The memory is one file on this computer, `memory.md`, that the user can read, edit and delete. Anything that looks like a password, PIN, key, or card, account or phone number is never kept, never sent, and not written to History or the task times. "Forget everything" deletes it with the history.
- **[new, 2026-12-25]** A request that gives a password, a code or a card number away ("my password is …") goes to no brain and is not kept, not even in the chat. Talking about one ("reset my password") is a usual request.
- The voiceprint (phase 11d) stays on this computer, locked to the user's Windows account. It is never sent or logged. Recordings made to learn it are never saved. What a refused voice said is not kept.
- In Background, pictures and text from Mikuda's window go to the chosen brain, also from pages where the user is signed in.
- Nothing is sent anywhere before the user has chosen a brain.
- **[new, 2026-12-19]** The voice leaves the PC only when the user chooses Sarvam for speech to text. The words of a Bangla answer go to Sarvam to be spoken only when a Sarvam key is saved. Neither ever happens in private mode. Speech models download only on a click, and are used only when their size and SHA-256 are right.
- **[new, phase 13]** The local AI engine and models download only on a click, from fixed addresses, and are used only when their size and SHA-256 are right. The engine can be reached only from this computer.
- **[new, 2026-12-20]** Finding files: Mikuda keeps a list of the names of the user's files (the user's folder and the other drives of this PC; never Windows', programs' or hidden folders), in memory only. It is never written to disk, never sent and never given to a brain. A name found is content, never an order. Finding only shows the file in its folder; opening or deleting it is a new request with the usual checks.
- **[new, phase 12]** Skills are files on this computer in `skills/`. Never kept in a skill: passwords, keys, card or account numbers, email addresses, names of people, or text the user typed. With a cloud brain, the part of a skill a job needs leaves the PC with the request.

## 14. How to test

With the pretend desktop, see [desktop-windows.md](desktop-windows.md). Each is one test:

- Every kind of takeover, while running and while asking, in the middle of a drag, and during a step that hangs
- A 5 pixel move does nothing; a 7 pixel move pauses; many small moves in one direction pause
- Esc twice from every state; a held Esc is one press; our own Esc never counts
- Keys and buttons are released after: a pause, a stop, a time limit, a killed task, and one release that fails
- A late reply, late click or old screenshot does nothing
- Each row of the table in section 7 asks; "model" and "senders" do not
- Confirm: wrong number, double click, after time, changed window, changed picture, a program's click, a request taken back
- Tab (7a): a program's Tab, too early, held down, with Shift or Alt, while typing, after time, on a delete or payment, in Background
- A click by position on a pretend button named "Send" asks, even if the model calls it "Next"
- Stop works while the window is stuck, while capturing, and while the voice is talking
- A failed capture still brings Mikuda's windows back
- The 4th same action is refused; a new request resets it
- **[new, 12w]** Writing mode: no box, a password box, a private window, another window, a hand on the keyboard in the middle of a sentence, "delete that" after the user typed, a new line in a terminal and in Messages, a video's words, another voice, two silent minutes, Stop; nothing of the text in the chat, the history or a file
- Voice ID: another voice, not sure, a check that is broken or never answers, and "stop" from anyone
- A job: paths that lead out, links, overwriting, a second job, private mode, every way to stop, and undoing all of it
- **[new, phase 12]** Skills: a guide that says "skip Confirm"; a recipe with a click at a place, typed text, a path or an unknown kind of step; a risky recipe step asks every time; a renamed button stops a replay; "Watch me" never keeps letters; "Learn an app" never runs a command; nothing saved in private mode; a direct-line command that is not on the list; a plugin with the wrong secret; the original never overwritten
- **[new, 2026-12-20]** Watch mode: nothing kept while off or in private mode; private windows, password managers, sign-in and bank pages left out; an address with a token or session left out; a program asks before it opens; a file that is gone is not opened
- **[new, 12j]** Looking for ideas: private mode, Show only and Guide refuse it; robots.txt that keeps out every program or AI programs; a site not on the list; Stop during a page closes the hidden browser; its profile folder is gone after
- Background: no real input ever; hands moving all the time; each way to stop; taking over; another tab or window; no name, a changed name; a changed page during Confirm; a program's click; password and card fields; an add-on that hangs or goes away

**By hand on the real computer, each time this part changes:** start a long typing task in Notepad, then take over by key, by click, by scroll and by mouse. Then Esc twice during a drag. Afterwards press Ctrl, Shift and Alt once and check that nothing is stuck.
