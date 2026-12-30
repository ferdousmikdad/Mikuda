# The user's own cloud, and the phone

Built 2026-12-27, off until the user sets it up. The rules are in [safety.md](safety.md) 12z.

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
| Putting it there and taking it out | `src/cloud/deploy.rs` |
| Sharing, and one host at a time | `src/cloud/host.rs` |
| A job from the phone, done on the computer | `src/brain/cloud.rs` |
| Settings > Phone and cloud | `src/window/cloud.js`, `src/window/cloud.rs` |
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

## What waits for a yes

Mails and comments that wait in the Planner go to the phone, whole, with a mark of every word. The yes comes back with that mark. The computer sends only if what waits there is still exactly the same, the yes is less than a day old, and it was not sent before. Something with a file, and WhatsApp, are shown on the phone but need the computer.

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
- The app looks for news only while it is open: every 3 seconds when something is on its way, else every 12. There is no message when a job is done and the app is closed.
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

## Running the tests

`npm install miniflare@4` in any folder outside this one (MIT), then:

```
MINIFLARE=/that/folder node cloud/test.mjs
MINIFLARE=/that/folder node cloud/together.mjs
MINIFLARE=/that/folder FLUTTER=/path/to/flutter node cloud/phone.mjs
```

Nothing leaves the computer: the internet and the AI are pretend.
