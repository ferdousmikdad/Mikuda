# The user's own cloud, and the phone

Built 2026-12-27, off until the user sets it up. The rules are in [safety.md](safety.md) 12z, and 12zg for the live screen, 12zh for the phone as mouse and keyboard, and 12zi for several computers.

## What it is for

The computer is the host while it is on. When it is off, the user's own small cloud goes on with what needs only words and public pages. The phone talks with both through the cloud.

| | Computer on | Computer off |
|---|---|---|
| Questions, texts, plans, marketing, research | The computer, with the AI chosen there | The cloud, with its own AI key |
| Design, code, pictures, files, apps | The computer | Waits: "Please open your computer" |
| Sending what waits | The computer, after a yes on the phone or a click | The yes is kept, and done when it is on again |

## The parts

| Part | Where |
|---|---|
| The program in the cloud: one file, no library | `cloud/worker.js` |
| Its tests, in Cloudflare's own runner on this computer | `cloud/test.mjs`, `cloud/together.mjs` |
| Putting it there, renewing it and taking it out | `src/cloud/deploy.rs` |
| Sharing, and one host at a time | `src/cloud/host.rs` |
| A job from the phone, done on the computer | `src/brain/cloud.rs` |
| Several computers: joining, names, "on my PC" | `src/cloud/bridge.rs` |
| Settings > Phone and cloud | `src/window/cloud.js`, `src/window/cloud.rs` |
| The live screen: the computer's side, the phone's side | `src/cloud/screen.rs`, `phone/lib/look.dart` |
| The phone as mouse and keyboard: the computer's side, the fingers | `src/cloud/screen/hand.rs`, `phone/lib/pad.dart` |
| What of the picture is new, and whether it is still the same; the straight line | `src/cloud/screen/frames.rs`, `src/cloud/screen/near.rs` |
| The phone app | `phone/` |

## Setting it up

The user makes a free Cloudflare account, presses "Open Cloudflare" (the page for a key opens with only "Workers scripts" and "Account settings: read" chosen), and pastes the key once. Mikuda puts the program there, gives the account a free address if it has none, waits until it answers, and sets 100 AI answers a day. The key and the computer's own key are in the safe store. The cloud knows only the mark (SHA-256) of each device's key.

The AI there is DeepSeek, ChatGPT, Gemini, Claude or OpenRouter, with the key and the model that are in Settings, Brain. The first is the usual one; with more than one, the phone can choose for each job while the computer is off.

"Remove my cloud" empties it and deletes the program there.

## How one host is kept

- The computer says each minute that it is on, and what it can do now. Busy, or with no AI, it says "nothing", so nobody waits for it. After 150 seconds without a word it counts as off; closing and private mode say so at once.
- Who takes a job gets a lease of 2 minutes and renews it. Only the holder of the lease can save. An answer that comes too late changes nothing.
- A step is saved when it is done. The next host goes on after the last saved step. After three breaks in one step the job ends with a reason.
- Nothing in the cloud sends, posts, pays or deletes. So a step that is done twice after a break can cost one more AI answer, and never tells somebody something twice.

## Several computers

Built 2027-01-02. In Settings, Phone and cloud, "Add a computer" shows a short line such as `m1a2b3/abcd-efgh-jkmn-pqrs-tuvw-xyz2`: the name of the user's cloud and a code. It is typed on the other computer under "Join my other computer". Both then show a number, and "Let it in" on the first ends it. No Cloudflare key is needed on the second.

- **The list** has every device with its name, its kind, and whether it is on. A computer counts as on for 150 seconds after its last word, a phone for 130.
- **The first computer** in the user's order does the jobs that any could do. When it is off, busy or has no AI, the next one does, then the cloud.
- **"On my PC, open …"**, "open … on my PC", "পিসিতে … খোলো", or the name of a computer sends that request there. "PC" is a Windows or Linux computer, "Mac" a Mac. If two fit, Mikuda asks. The answer comes back into the chat here. A question or a reminder that only ends in "on my PC" stays here.
- **What is shared:** tasks are the same on all. Helpers, and what waits for a yes, belong to the computer they came from: the phone sees them, the other computers cannot change them.
- **Removed:** the key is marked as removed, so the computer knows that it is out and forgets its keys. A cloud that does not know a key for another reason changes nothing on the computer.
- **When the computer that set it up is gone,** another can take care of the cloud with a new Cloudflare key: "Take care of it here".

A cloud with an older program needs "Update my cloud" first. Phones linked before stay linked.

## Files between devices

Built 2027-01-02 (`safety.md` 12zj). In Settings, Phone and cloud, "Files for my other devices": nothing, chosen folders, or the whole computer, and the switch "Full control of files".

- **Bring and send.** On another computer under "Files on my other computers": look around, find by name, Bring, and "Send a file there". On the phone: Settings, My computers, Files. Or say "bring the invoice PDF from my PC", "send budget.xlsx to my Mac", "পিসি থেকে ইনভয়েস আনো". When several fit, Mikuda asks "Which one?" and takes a number or a part of the name for two minutes.
- **Where they land:** Downloads, "From my devices". On the phone: Downloads, Mikuda (Android 10 or newer).
- **The way.** The one who asks opens a line through the cloud; the computer looks every five seconds and answers. Then both try the straight way in the same network: a Mac opens a door for it, and a Windows computer only goes out to that door, so Windows asks no firewall question. Between two Windows computers, and between a Windows computer and the phone, it goes through the cloud.
- **Pieces** of 512 KB, at most four ahead. When the line breaks, it goes on where it stopped, up to six tries; a half file waits seven days. At the end the SHA-256 of the whole file decides.
- **The keys** (`src/cloud/ring.rs`): one for the computers, and one for each phone, which came with its picture. The computer that set up the cloud makes them. Each change is locked with the key before it, and the cloud keeps the last 60 changes. A computer that was away for longer must be added again.
- **Not in it:** whole folders, files of the phone (a phone can send one that the user picks), and on Linux files cannot come in yet.

## One computer from another

Built 2027-01-02 (`safety.md` 12zk). At the computer that will be seen: Settings, Phone and cloud, "My other computers may see this screen", and below it "… may control this computer". Then, at the other one, click it in the list: **See it** or **Control**. macOS or Windows asks for the finger or password first.

- **Over the whole window** comes its screen. A click, right click, double click, drag, scroll, letters in every language and shortcuts go there. Cmd on a Mac is Ctrl on a PC, and the other way round. "Only look" gives control back, "Next screen" changes the screen, "Stop everything there" stops Mikuda there, "Close" ends it.
- **Esc twice** is still this computer's own Stop, and goes to the other one too. Keys that this system keeps for itself (Cmd+Tab, the Windows key) stay here.
- **The way.** It takes up to 5 seconds until the other computer sees that it is asked. Then both try the straight way in the same network: the other computer's door when it has one, else a door here. Between two Windows computers it goes through the cloud, at most 500 KB a second.
- **The code:** `src/cloud/screen.rs` shows, `src/cloud/screen/visit.rs` looks, `src/window/visit.js` draws. The cloud passes it over the line for files, with `for=screen`.
- **Not in it:** the sound of the other computer, copy and paste between the two, opening it by voice, and looking from Linux (a Linux computer can be looked at).

The phone app and the computers must be updated together, because the key of a look changed.

## The phone that is always on

Built 2027-01-02 (`safety.md` 12zl), for Android 8 and newer. On the phone: Settings, "This phone works when my computers are off". First an AI and its key, which is tried with one small question; then the switch.

- **The order** is the computers, then the phones that were let, then the cloud. The phone says each minute what it can do, as a computer does. When it pauses it says so, and the cloud goes on.
- **It runs** in a service of Android (`WorkService.kt`) with a Flutter engine of its own (`lib/worker.dart`), which has the safe store and nothing else: no microphone, no camera. It has a file of its own, so the app and the service never write in one. It starts again after the phone or the app was restarted.
- **The kind of the service is "special use".** Android ends the usual kind for data after 6 hours a day, and does not let it start with the phone. In the Play Store this kind must be explained, with a video. So that is work to do before the app goes there.
- **Battery.** Under 20 % it pauses, and goes on from 25 % or on the charger. While it waits for the charger the phone may sleep. Android may put it to sleep with the screen off: the page opens Android's own list, and says what Xiaomi, Oppo, Vivo, Huawei and Samsung want besides.
- **Research** is the same as in the cloud: `robots.txt`, one page for each site, and each claim looked up in what was read. As a phone is in the home network, the address a name leads to is looked at too, and only public ones are opened.
- **A message** comes when a job that was asked on this phone is done, also by another device. Only while this is on, and not while the app is open.

### Daily jobs

On the phone: plus, "A daily job". Words, a kind and a time; ten at most. The cloud keeps them, so one begins at its time whoever is on, and the order above decides who does it. It begins once a day. One that is more than 3 hours late waits for the next day, and none begins while yesterday's is still not done. When the phone is in another time zone, they move with it. They are not the daily jobs of a computer, which stay there.

The cloud's program is version 6: "Update my cloud".

## What waits for a yes

Mails and comments that wait in the Planner go to the phone, whole, with a mark of every word. The yes comes back with that mark. The computer sends only if what waits there is still exactly the same, the yes is less than a day old, and it was not sent before. Something with a file, and WhatsApp, are shown on the phone but need the computer.

## The live screen

Off until the user switches on "My phone may see this screen". Then the computer sign at the top of the phone app opens it.

1. The phone asks for the user's face, finger or code, and opens a line to the cloud.
2. The computer looks at the cloud every 5 seconds. It sees that a phone asks, and opens a line of its own. So the first picture comes after some seconds.
3. The phone shows that it has the key. Only then pictures go: at most two a second while the phone only looks over the cloud, only when something changed, and only so many as arrive. A slow line gives fewer pictures, never a queue.
4. A picture is at most 1440 dots wide. Pictures of our own window were 70 to 85 KB; a full, busy screen can be several times that. A phone app from 0.3.0 on gets only the parts that changed. Over the cloud never more than about 500 KB a second go, so a film uses at most 30 MB a minute and gets slower instead (a sum, not measured: live test 610); a quiet screen uses almost nothing.

The phone can zoom, change between several screens, press Stop, and ask for something. What needs the computer begins there after a click, or by itself when the user allowed that; then it works on web pages in the background, which the live screen shows only if that window is in front.

### The phone as mouse and keyboard

Off until the user switches on "My phone may control this computer", below the first switch. Then the hand sign at the top of the live page asks for control.

| On the phone | On the computer |
|---|---|
| Tap | Click. Twice quickly at one place: double click |
| Hold | Right click |
| Hold, then move | Drag |
| Two fingers up or down (or one, when not zoomed) | Scroll |
| Two fingers apart | Only the picture on the phone gets bigger. One finger then moves it |
| The mouse sign: trackpad | One finger moves the pointer, a tap clicks where it is. For small buttons |
| The line below: "Type on the computer" | The whole text goes to where the cursor is, in English and Bangla |
| Esc, Tab, Enter, ⌫, arrows, Copy, Paste, Undo, Select all, Save, Switch app | The same, with Cmd on a Mac and Ctrl elsewhere |
| The star | Back to asking Mikuda. "Back to the keys" returns |

While something moves, the computer looks up to 14 times a second, else 4 times. How many arrive depends on the way: in the same Wi-Fi the phone goes straight to a Mac, with nothing over the internet but a word now and then, and a sharper picture (1920 dots). Else it goes over the cloud, with up to 3 messages on their way. If the Wi-Fi has "guest" rules that keep devices apart, or the Mac's firewall says no, the cloud goes on. On Windows the straight way is not built: it would open a question of the Windows firewall.

Cloudflare's free plan counts 100,000 requests a day, and 20 of these small messages as one (from memory, not checked). So hours of control over the cloud fit in it; in the same Wi-Fi it uses almost none.

It cannot wake or unlock the computer, type a password, or use a window that runs as administrator on Windows.

A computer that sleeps or is off shows nothing. A locked one shows only its lock screen, and Mikuda cannot unlock it.

A cloud from before 2027-01-01 needs the new program: Settings shows "Update my cloud". A phone linked before has no key for the screen: unlink it and link it again.

## The phone app

Flutter, first for Android (7 and newer). The iPhone needs the full Xcode.

| Works with no internet | Needs the cloud |
|---|---|
| Tasks and reminders, typed or said, in English and Bangla; they ring also when the app is closed | Questions, research, texts, plans |
| The time, the date, "what is on today" | A yes for what waits |
| Reading all that came before: chats, results, tasks | Seeing what is new |

- What is asked with no internet waits on the phone and goes later. Each job gets its name on the phone, so one that is sent twice is begun once.
- A yes asks for the user's face, finger or code each time, and shows every word before. A phone with no lock cannot say yes. A "no" needs none.
- The key is in Android's safe store; the rest is in the app's own file, left out of backups. Unlinking deletes both.
- The app looks for news only while it is open: every 3 seconds when something is on its way, else every 12. A message when a job is done and the app is closed comes only while "This phone works" is on.
- The phone's own service turns the voice into words. It may use the internet.

| Library | Licence | For |
|---|---|---|
| flutter_local_notifications, timezone | BSD | Reminders |
| flutter_secure_storage | BSD | The key |
| local_auth | BSD | Face, finger or code |
| speech_to_text | BSD | Hearing |
| flutter_tts | MIT | Speaking |
| qr_code_dart_scan (with camera and zxing_lib) | MIT, BSD, Apache | The code |
| path_provider | BSD | Its own folder |
| cryptography | Apache 2.0 | Opening the locked pictures of the live screen |

## Running the tests

`npm install miniflare@4` in any folder outside this one (MIT), then:

```
MINIFLARE=/that/folder node cloud/test.mjs
MINIFLARE=/that/folder node cloud/together.mjs
MINIFLARE=/that/folder FLUTTER=/path/to/flutter node cloud/phone.mjs
MINIFLARE=/that/folder FLUTTER=/path/to/flutter node cloud/look.mjs
```

Nothing leaves the computer: the internet and the AI are pretend.
