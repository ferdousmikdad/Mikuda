# Connected apps

What Mikuda does with the user's own mail, calendar, files and work apps. The rules are in [safety.md](safety.md) 12y. Off until the user connects an app.

## Where things are

| File | What it does |
|---|---|
| `src/apps/mod.rs` | The list of apps, connecting, the two switches, sending one that waits |
| `sign.rs` | Sign-in in the browser; keys in the system's safe store |
| `wire.rs` | The one way to the internet. https only, no redirects. Tests put a pretend one here |
| `google.rs` | Gmail, Calendar and Drive by Google's own doors. Nothing deletes |
| `mcp.rs` | An app's official server (Notion, Linear, GitHub), and the kind of each tool, by its name |
| `asks.rs` | What a request asks, in English and Bangla |
| `mail.rs` | Three groups: answer today, good to know, can wait |
| `follow.rs` | Mails with no answer, and promises. By rules |
| `outbox.rs` | What waits to be sent. Each goes out once |
| `power.rs` | What may be sent with no click |
| `brief.rs` | What the apps add to the morning and evening talk. By rules |
| `src/life/people.rs` | The people book |
| `src/brain/apps.rs` | The worker's part: who, what, which file, and when a brain writes |

## How a request goes

1. `asks` says what was asked. With no app connected for it, the request goes the old way.
2. Our code finds the person and the file. No one, two of one name, or two files: it asks and sends nothing.
3. A brain gets only what it needs, with no tools. For Notion, Linear and GitHub it names a tool in words, and our code decides if it may be used.
4. What others would see goes into the outbox. A click on Send in My day sends it, or a power, when the user's own words named that person and nothing that was read had a part in the text.

## Google

Google gives mail only to a project it checked, or to the user's own project. So each user makes a small free one, once, and pastes its two names. While it is "in testing" the sign-in ends after 7 days.

## WhatsApp

Mikuda opens WhatsApp's own link: the chat with the words in it. The user presses Send there. A power only saves the click in Mikuda.

## Sharing out work, and the second look

- "Make a campaign for …", "share out the work: …". `src/life/projects.rs` reads the plan strictly and keeps every part; `src/brain/share.rs` does the parts one after the other. Each helper reads what the ones before it made.
- "Go on with …" goes on after a break. Nothing that is done is done again.
- `src/brain/second.rs` checks posts, plans and mails that a brain wrote. One round of mending. What is still in doubt is shown, and is never sent by a power. The switch is in Settings, Brain.

## Zapier

For apps with no door of their own. The user makes a server at Zapier, picks each action there and pastes its token. Mikuda uses only those single actions, by their names. Zapier's own tools, which switch actions on or run any action, are never used. What only looks up is done; everything else waits for a yes; what pays, refunds, buys or deletes is never done. A server where Zapier picks the actions shows only its own tools, so nothing works with it, on purpose.

What is asked and found goes through Zapier. Zapier said on 2026-12-28 that a call costs nothing "for a limited time" (docs.zapier.com/mcp).
