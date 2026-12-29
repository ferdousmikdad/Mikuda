# The character, the bar and the cursor

Phase N3. Colours, sizes and pictures are in [look.md](look.md). This file says how it behaves. Finished drawing code: `moved/src/character/`.

## 1. What the user sees

- The head on its blue cloud floats above other windows, at the top in the middle at first, where a notch would be.
- A long answer is cut short on one line. With the mouse on it, the bar grows down and shows all of it, up to 8 lines, and it stays while the mouse is there.
- Below it, a glass bar of **one row** shows what Mikuda is doing, as a short title such as "Playing 2048" or "Drafting the Excalidraw sketch". It is only as wide as its words. The bar is hidden when there is nothing to say.
- **A small black box** says what the user must see right where they look: a question beside what will be clicked ("Tab to send"), or a question or problem beside our cursor ("What comes after Design?"). If it cannot be shown there, it is on the bar.
- The user can drag the character anywhere. It remembers its place.
- A small X appears at the top left **only while the mouse is over it**. It closes Mikuda.
- **Notch style** (Settings, General, Style; or "notch mode"): instead of the floating cloud, a bar hangs from the top edge of the main monitor, in the middle, flat on top and round below. It is the same bar, in the same colours: a small Mikuda at the left (moods and fun faces too), the words, then the buttons. Idle it is small and shows only the face. It cannot be dragged and has no X: Quit is in Settings. A click on the face starts typing; a click on the words opens the quick panel. Answers slide down out of it. It stays over full-screen apps too (asked for by the user on 2026-12-29), as people work in full screen. With "Hide in full screen" on in Settings, General, it hides while an app fills the screen and Mikuda has nothing to say. Settings, General, Notch screen puts it on the main screen or on the one the mouse is on. "Floating mode" brings the cloud back. **At rest (asked for by the user on 2026-12-29)** only a thin light line with round ends stays at the top. The mouse on it, a word or a job opens it softly: the line becomes the notch with Mikuda's face. One click there writes, two open the quick panel. It is never wider than its words need, and it goes back to the line half a second after the mouse left.

## 2. When each mood shows

| Mood | When | Bar |
|---|---|---|
| Idle | Nothing to do | Hidden |
| Listening | Hearing the user, or a follow-up needs no name | Listening, Stop |
| Typing | The user types a request | A text box, Stop |
| Thinking | Work is running, and nothing was clicked or typed in the last 0.7 s | The title of the work (or Thinking) with three jumping dots, Stop |
| Working | Something was clicked or typed in the last 0.7 s | The title of the work (or Working), Stop |
| Asking | Waiting for a yes | "Shall I do this?" and Stop; the question is in the small box beside the target. With no place for it: the question with a ring, Cancel, Confirm, Stop. The notch always shows it so too, beside the small box: either answers |
| Paused | The user took over | Paused, Resume, Stop |
| Error | Paused because of a problem | The problem in plain words, Resume, Stop |
| Done | For 1.5 s after work ends well | Done, Stop |
| Stopped | After an emergency stop | Stopped |

- Every mood can be stopped, except idle and stopped.
- An error stays until the user does something.

## 2b. Fun faces

Only while idle, and only the look changes. Any other mood hides them at once. See `src/character/fun.rs`.

| Face | Looks like | When | Bar, once |
|---|---|---|---|
| Music | Headphones, happy eyes and cheeks, a little dance (nod and swing), notes. The bar shows the song: its cover, its name and moving sound bars, under the cloud or in the notch, and only while idle | Another app plays sound for 4 s; off 8 s after it stops | "Vibing to your song 🎶", only when Windows does not say which song |
| Dance | Smiling eyes, cheeks, swinging and hopping, notes (headphones if music plays) | "dance", "নাচো": 12 s. Music for over a minute: 15 s each minute | The answer |
| Happy | Smiling eyes, pink cheeks, little jumps | 5 s after work went well; "thank you", "ধন্যবাদ": 6 s | "You're welcome! 😊" |
| Sleepy | Nearly shut eyes, Z's, slow breathing | 10 minutes unused; "go to sleep". Wakes on mouse over it, listening or typing | "Zzz… call me when you need me" |
| Cool | Sunglasses | "be cool", "put on your sunglasses": 30 s | "Feeling cool 😎" |

Words asked for first; then happy after work; then music; then sleepy. A message never covers an answer on the bar.

**Who works, in the notch (phase 50):** while helpers work, up to three of their faces stand at the end of its words, also when the notch at the right edge is switched off.

## 3. Clicks and dragging

- The whole cloud can be dragged. A move under **5 pixels** is a click, not a drag.
- A click on the character or on the words of the bar starts typing a request.
- The X is pressed, never dragged.
- Act when the button is let go, and only if it was pressed on the same button.
- The windows **never take focus** on a normal click, so the app the user works in stays in front. Only typing takes focus.
- Buttons may not overlap, and all must stay inside the window and on the screen, at every scaling. Test this.
- The character must not move when the bar grows, shrinks or appears.
- Keep the whole thing on the screen. If its saved monitor is gone, bring it back to the main one.

## 4. Typing a request

1. A click pauses any running work first. Only then does the bar take focus.
2. It accepts every language and emoji, and paste. Backspace removes one whole character, also when it is made of several parts.
3. Enter sends, Esc cancels. An empty request is not sent.
4. Clicking elsewhere cancels the typing.
5. Afterwards give focus back to the app from before, **but only if** the user has not switched apps.
6. Canceling leaves the work paused. Resuming is the user's choice.

## 5. Staying out of the way

- The windows are left out of the model's pictures ([desktop-windows.md](desktop-windows.md) section 2).
- **Lesson:** Mikuda must be able to click what is *under* Mikuda. When its own pointer moves over the character, let clicks pass through until the pointer leaves or the work ends. The user must still be able to press Stop and Confirm, so keep this time as short as possible.
- A layer for drawings (circles, arrows, words, our cursor) covers all screens and never takes a click.

## 6. Moving

About 30 pictures a second, and only redraw when something changed. `moved/src/character/motion.rs` has the curves.

- Pops up over 450 ms when it first appears: a little too big, then right.
- A small bounce of 320 ms when the mood changes.
- The head floats up and down by 1.5 points. The cloud stays still.
- Listening: the head swells with the voice.
- The cloud turns once in 20 s, **only** while thinking or working, then settles back by the shorter way.
- Blinks for 130 ms every 4.2 s when idle. The eyes follow the pointer when idle or listening, 3 steps at most.
- A stall must not make things jump: count at most 0.1 s a picture.

## 7. Our cursor

- Shown **only while Mikuda works**, at the place where it acts. Not while idle.
- **Lesson:** an icon that followed the user's own pointer was built and removed. It lagged and looked choppy. Do not bring it back.
- It must move with the real pointer's glide, drawn from the same clock, not chasing after it. Aim for 60 pictures a second while it moves.
- Show the user pictures of shape and colour **before** building it.

## 8. Drawing helpers to write new

`face.rs` needs three helpers: **fill** a shape with a colour, draw a **line** along a path with round ends and corners, and make a **round**-cornered box from place, size and corner size. If a box has no width or height, draw nothing. Use smooth edges. They were left out on purpose: the old ones were not ours.

## 9. Words on the bar

Our own words. Keep them together in one file, so they can be translated.

| Place | Words |
|---|---|
| Moods | Listening · Thinking · Working · Done · Paused · Stopped |
| Asking | "Shall I do this?" on the bar; in the box "Tab to send" or "Click here to delete" |
| Time left | A ring that runs down |
| Title | Made from the request with no model trip: "play 2048" gives "Playing 2048" |
| Buttons | Confirm · Cancel · Resume |
| Empty text box | "What can I do for you?" |
| The user took over | "Over to you" |
| The screen changed | "The screen changed, so I did not do it" |

## 10. How to test

- Draw every mood to a picture file and look at it.
- With the pretend display: each button answers once. Check for overlapping and off-screen parts at 100%, 150% and 200%.
- By hand on the real screen, with the user: every mood, dragging, X on hover, a real Confirm and Stop click, typing বাংলা and an emoji, and Mikuda clicking something that is under itself.
