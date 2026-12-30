# Connected apps

What Mikuda does with the user's own mail, calendar, files and work apps. The rules are in [safety.md](safety.md) 12y. Off until the user connects an app.

## Where things are

| File | What it does |
|---|---|
| `src/apps/list.rs`, `more.tsv` | The 191 apps in groups, and those the user adds by an address. A new app with its own page to sign in is one line in `more.tsv` |
| `src/apps/mod.rs` | Connecting, the two switches, sending one that waits |
| `sign.rs` | Sign-in in the browser; asking for reading only; keys in the system's safe store |
| `wire.rs` | The one way to the internet. https only, no redirects. Tests put a pretend one here |
| `google.rs` | Gmail, Calendar and Drive by Google's own doors. Nothing deletes |
| `office.rs` | Google Docs, Sheets and Slides: the few steps there are, each checked against the file as it is |
| `looks.rs` | Free questions about mail, calendar and files: find and read, nothing else |
| `mcp.rs` | An app's official server, and the kind of each tool, by its name |
| `asks.rs` | What a request asks, in English and Bangla |
| `mail.rs` | Three groups: answer today, good to know, can wait |
| `follow.rs` | Mails with no answer, and promises. By rules |
| `outbox.rs` | What waits to be sent. Each goes out once |
| `power.rs` | What may be sent with no click |
| `src/said.rs` | What the user's own request orders: then the words are the yes (safety 7b) |
| `brief.rs` | What the apps add to the morning and evening talk. By rules |
| `src/life/people.rs` | The people book |
| `src/brain/apps.rs` | The worker's part: who, what, which file, and when a brain writes |

## How a request goes

1. `asks` says what was asked. With no app connected for it, the request goes the old way.
2. Our code finds the person and the file. No one, two of one name, or two files: it asks and sends nothing.
3. A brain gets only what it needs, with no tools. For a work app it names a tool in words, and our code decides if it may be used.
4. What others would see goes into the outbox. It goes at once when the user's own request says to send it, after 4 seconds to stop it. Else "send it", a click on Send in the Planner, or a power sends it: a power when the user's own words named that person and nothing that was read had a part in the text.

## Google

Google gives mail only to a project it knows. Connect asks once for the file of such a project; "I have no file" leads through making a small free one, one step at a time. The sign-in begins right after the file is chosen. "Publish app" there ends the sign-in every 7 days; Google then warns that it did not check the app, as it is the user's own.

Each Google app has its own Connect. "Connect all of Google" in the small window does the rest with one sign-in. Only what the user left ticked at Google is on. Docs, Sheets and Slides connect Drive too, only for reading, as files are found there by name.

**Docs, Sheets and Slides:** a brain picks from a short list of steps: find, read, add text, change words, add a row, set a cell, add a slide. It can only use a file it found for this request or that the user linked. Every change waits in the Planner, whole. Words are changed only when they are there exactly once and the file is still as it was read. Mikuda never writes a formula, as one could send the table elsewhere. Nothing deletes a file or shares it.

**With no project for anybody:** the maker puts the file Google gives for a Desktop client at `installer/google.json` (never committed) and builds the installer. Then Connect works at once. Google lets 100 people in all use a project it has not checked, and shows them a warning. For more it must check Mikuda, which for reading mail means a yearly security test that costs money.

**Questions in the user's own words:** "look at my Gmail, which should I read" sorts the new mail; "do I have a mail from the bank", "am I free on Friday" and "what is in my Google Drive" are looked up with `looks.rs`. It can only find and read, and a mail or a file only when it was found for this request. "Open Gmail", and words about a tab or the browser, still go to the screen.

## The Apps page

Settings, Apps, or the plug on the left bar: search, "Add your own", the connected apps first, and groups in two columns with six apps each and "See all". Inside a group the search stays in that group, unless it finds nothing there. A click on "Connected" opens what can be set. The small signs are drawn by us (`src/window/logos.js`); an app without one gets its first letter on a colour of its own. Every app has the same button, Connect, and one small window for all that follows: the key or the Google file if one is needed, the wait for the browser with the link to copy, and at the end what to ask first.

- **An app is found by its name** in the request, after "in", "my", "to" and the like ("add milk to my list in Todoist"), and only when it is connected. A name that is also a usual word, like Make, Square or Kit, needs "in" or "from" before it.
- **Not every app lets every program in.** Some may refuse Mikuda; then the page says so and names Zapier.
- **Slack** lets in only programs registered there. Mikuda is registered, with sign-in for a program on a computer (PKCE), so there is no secret; its name at Slack stands in `installer/slack.txt` (not in git) and goes in when the installer is built. Without it Slack is not on the page. The browser comes back to `localhost` at one of three known ports. **Until Slack takes Mikuda into its Marketplace, it works only in the one workspace it was registered in.** It asks for reading; `chat:write` only after "May also make changes", and each message waits.
- **What an app costs there** is between the user and the app: some count each search or picture as a credit. Making something always waits for a yes.
- **Checked on 2026-12-30:** each address in `more.tsv` is on the maker's own domain and offers a sign-in for new programs. Only that public answer was read; none of them was signed in to.
- **Not on the list:** Asana, HubSpot, Box and Zoom, as each wants a program that its maker registered there first. Zapier reaches them.

## WhatsApp

Mikuda opens WhatsApp's own link: the chat with the words in it. The user presses Send there. A power only saves the click in Mikuda.

## Sharing out work, and the second look

- "Make a campaign for …", "share out the work: …". `src/life/projects.rs` reads the plan strictly and keeps every part; `src/brain/share.rs` does the parts one after the other. Each helper reads what the ones before it made.
- "Go on with …" goes on after a break. Nothing that is done is done again.
- `src/brain/second.rs` checks posts, plans and mails that a brain wrote. One round of mending. What is still in doubt is shown, and is never sent by a power. The switch is in Settings, Brain.

## Zapier

For apps with no door of their own. The user makes a server at Zapier, picks each action there and pastes its token. Mikuda uses only those single actions, by their names. Zapier's own tools, which switch actions on or run any action, are never used. What only looks up is done; everything else waits for a yes; what pays, refunds, buys or deletes is never done. A server where Zapier picks the actions shows only its own tools, so nothing works with it, on purpose.

What is asked and found goes through Zapier. Zapier said on 2026-12-28 that a call costs nothing "for a limited time" (docs.zapier.com/mcp).
