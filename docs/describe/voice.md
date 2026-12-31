# Voice: hearing and speaking

Phase N5. Everything runs on this PC, unless the user chooses Sarvam for Bangla (section 4a). Code: `src/voice`, and `sound.rs`, `talk_key.rs` and `voice_process.rs` in `src/system/windows`. On a Mac it hears but does not speak yet (section 10).

## 1. What the user can do

| Say or do | What happens |
|---|---|
| "Hey Mikuda, open Figma" | Does it |
| "Hey Mikuda", then a request within 8 s | Does it |
| Hold Ctrl+Space, speak, let go | Does it, no name needed |
| Tap Ctrl+Space (shorter than 0.35 s), speak | Listens until 0.8 s of quiet after the words, then does it, no name needed. A second tap ends it at once; 6 s with nothing said ends it too. Esc twice throws it away. The microphone button does the same with a click |
| A follow-up within 8 s after Mikuda is done | Does it, no name needed, unless another app played sound in the last 2 s: then the name is needed, so a video cannot start work |
| "Stop" while it works | Stops |
| "Hey Mikuda, no, dogs instead" while it works | Changes course: the action in progress finishes, the rest of the old work ends, and the brain goes on from what was done |
| Ctrl+Space while it acts | Counts as taking over, so it pauses at once (section 3 of safety.md); then the spoken request goes on from what was done |
| "Stop", "wait", "quiet" or "Hey Mikuda" while it talks | It stops talking. "Stop" also ends the work |
| "Bye", "that's all", or silence | The conversation ends |

Switches: wake word on or off, speak replies on or off, girl or boy voice, only answer to my voice (section 9). Follow-ups need the wake word switched on.

**Get the voice** (`src/voice/pack.rs`): one click in the setup or Settings > Voice gets every missing file from GitHub and Hugging Face, 491 MB in all (on a Mac 446 MB), with "Small and fast" as the speech model. Each has a fixed size and SHA-256 in the program, and only the files named there are unpacked, never `espeak-ng-data` (GPL). Nothing is downloaded without the click. A download that broke off goes on where it was, also after a restart; Stop throws it away.

## 2. Microphone

- 16,000 samples a second, one channel, in pieces of 20 ms. Change the sound from whatever the device gives.
- Open **only** while the wake word is on, the key is held, or a tapped request is being said. Windows shows its microphone sign then, and the user must be able to trust it.
- Never block the sound device. If we are slow, drop a piece.
- If the device goes away, say so. A short gap is no error.
- **Which one (2026-12-20):** Settings > Voice lists the microphones that work now, the usual one first. The choice is kept by its id; if that one is unplugged, the usual one is used. A new choice opens an open microphone again. Windows only; a Mac uses its usual one.

## 3. When someone starts and stops talking

**Write this new.** The old way of splitting speech came too close to code that is not ours. What it must do:

- Learn how loud the room is and follow it slowly, so a fan does not count as speech.
- Start when it is clearly louder than the room for about 40 ms. Keep the 200 ms from before, or a soft "h" is lost.
- Once started, accept quieter sound, so soft ends of words stay.
- End after **0.8 s** of quiet. With 0.5 s, people were cut off while breathing.
- After 0.2 s of quiet, already start turning it into text. If the person goes on, throw that away. This saves over half a second.
- Less than 160 ms of real sound is a knock. Drop it.
- No more than 15 s at once.
- Worth trying: Silero, a small speech detector that the voice library can run. It tells speech from noise better than loudness does. Check its license first.

## 4. Speech to text

- The whisper.cpp server, on a random port only this PC can reach, on the processor, up to 8 threads. With the English `base.en` model, about 0.3 to 0.4 s a sentence.
- The bigger `small.en` took 1.3 s and was not clearly better. The user cares more about speed.
- Give it a hint with every sentence: "Commands for the assistant called Mikuda." and the names of open and installed apps, up to 400 letters. **Never put "Hey Mikuda" in the hint**: Whisper then thinks it was already said and leaves it out. Only English models get the hint: it pulls other languages towards English.
- **Whisper makes up words for silence**, such as "Thanks for watching". Do not send silence, and drop those sentences.
- It writes notes like [BLANK_AUDIO]. Remove them.
- It wants a sound file: make a plain WAV in memory, 16-bit, one channel. Write this new.
- It spells the name in many ways. After "hey", up to 2 wrong letters are fine.

### 4a. Choosing the model (2026-12-19)

Settings > Voice > Speech to text. Code: `src/voice/models.rs`, `src/voice/sarvam.rs`.

| Choice | File | Size | Note |
|---|---|---|---|
| **Small and fast** | `small-fast`, four files | 75 MB | The first choice (2027-01-01). TinyASR, run by tinyasr, both Apache 2.0. English and Bangla; it finds out which one |
| English, fast | `ggml-base.en.bin` | 148 MB | The first one until 2027-01-01. Who has it and chose nothing keeps it until "Small and fast" is here |
| English, better recognition | `ggml-small.en-q5_1.bin` | 190 MB | Whisper small.en; may be slower on an old PC |
| Bangla, fast | `bangla-fast`, four files | 94 MB | Vosk's small Bangla model (Alpha Cephei), a streaming Zipformer packed for sherpa-onnx, Apache 2.0. The voice library (21 MB on a Mac, 29 MB on Windows) comes with it when it is not here yet |
| Bangla | `SayedShaun/bengali-whisper-medium-ggml`, q8_0 | 823 MB | Whisper Medium trained on Bangla (Bengali.AI), Apache 2.0 |
| Many languages | `ggml-large-v3-turbo-q5_0.bin` | 574 MB | Finds the language itself; weak in Bangla |
| Cloud: Sarvam | none | | `saaras:v4`; fewest mistakes in Bangla; needs a Sarvam key |
| Your own | a whisper.cpp `.bin` | | Added by name, language and path; kept in `hearing-models.txt` |

- **Nothing downloads until the user clicks Download.** A download goes beside its place first, and is used only when its size and SHA-256 are right. When the line breaks, or gives nothing for 15 s, it goes on from where it was; after 4 tries in a row with nothing new it stops and says so. Stop, or a broken download, leaves nothing behind.
- A file the user adds must start like every whisper.cpp model (`lmgg`). Other formats (.safetensors, .onnx, .nemo, .gguf) are refused with a reason. Removing it only forgets it; the file stays.
- The choice is the `hearing` setting. Whisper is started again with the new model and language at the next sentence; no restart.
- Plain Whisper is weak in Bangla: in one test of 1,001 Bangla clips, Whisper large-v3 got about 72 of 100 words wrong. Sarvam got about 18, and the Bangla Whisper Medium about 14 on clean read speech (FLEURS, another test).
- **Bangla, fast** is no Whisper: `mikuda ear-process` runs it through sherpa-onnx, in a process of its own (`src/voice/fast_bangla.rs`, `src/system/ear_process.rs`), about 270 MB of memory while it is chosen. On an M1 it is ready in 0.7 s and writes a 2 s sentence in under 0.1 s. By its makers it gets 21 of 100 words wrong on FLEURS, against 14 for the big one. It writes no commas or full stops, and English words badly. It is told to expect Mikuda's name, which it otherwise wrote as "মিউজ". It is not offered on Linux, where the library is not built yet.
- **Small and fast** is no Whisper either: `mikuda tiny-process` runs it (`src/voice/tiny.rs`), with the engine as an unchanged copy in `tinyasr/`. It needs no voice library and no Whisper, and is there on every system.
  - It looks which language was spoken, for a whole sentence at once: a sentence with both is written in one. When it is less than 95% sure, as with most short commands, both are written, and the one with words Mikuda knows (its name, stop, bye, a setting) counts, else the likelier.
  - Half a second of quiet goes before and after the sound. When nothing comes although somebody spoke, it is tried again with 0.3 s and with 1 s.
  - It is told to expect the name (score 2.5), "Mikuda stop" and "Claude Code".
  - In Settings it can be held to one language (`hearing_language`). Switching Mikuda's own language frees it, if it was held to the other.
  - On an M1 with Mac voices: ready in 0.1 to 1.4 s, a sentence in 0.02 to 0.25 s, 166 MB of memory with both languages.
- "Use Bangla recognition" and Bangla mode take the big one when it is here, else a small one that is here. "Use small and fast" takes that one. "Use fast Bangla recognition" takes the small one.
- **Sarvam** is used only when it is chosen and a Sarvam key is saved, and **never in private mode**: then it says so and sends nothing. The sound goes to Sarvam in India.
- With a Bangla model the ears know Bangla for the name (মিকুডা and its spellings), hey, stop (থামো), bye (বাই), wait and quiet. Instant commands are English only for now; a brain understands Bangla, and is told to answer in the request's language.

## 5. Was it meant for Mikuda

`src/voice/heard.rs` has the rules and tests. In short:

- "Stop" alone counts only while work is running.
- While Mikuda hears the PC's own sound ("what is this reel saying"), a spoken "stop" ("Mikuda, stop") ends only the hearing, and what was heard is summed up. The Stop button and Esc twice end it all.
- **Voice never says yes** to a risky action.
- A request while paused resumes first, because the user is asking for something new. A follow-up window opening by itself must not resume.
- In a follow-up, ignore small words ("um", "thanks").
- If most words are the same as what Mikuda just said, it is hearing itself. Ignore it.
- While it talks, look through the last 2.2 s once a second for "stop" or the name. A word that is in its own sentence does not count.
- If the user takes over, the follow-up window closes, so talk in the room cannot start work.
- While a follow-up is open, Mikuda looks 4 times a second whether another app plays sound (Windows' own dings do not count, nor Mikuda's own voice). Speech that begins while one did, or up to 2 s after, needs the name. The first time words come that way, the bar says "Sound is playing, so say "Mikuda" first." Mac and Linux cannot tell yet, so there it is as before.

## 6. Speaking

- Kokoro, 24,000 samples a second. Girl: `af_heart`, number 3. Boy: `am_michael`, number 16, raised by 1.15 to sound younger. Ask for slower speech by the same amount, or he talks too fast.
- It runs **in its own process**, so a crash in the voice library cannot close Mikuda.
- Speak sentence by sentence as the reply arrives. Make the next sentence while this one plays, so there is no gap.
- A full stop ends a sentence only before a space: "3.5" and "github.com" do not. Cut at 200 letters if there is none.
- Cutting off must be **at once**: drop what is queued, and also what the sound device already holds.
- Count 300 ms after the last sound as still talking, for the echo in the room.
- Loading takes about 4 s and 1 GB of memory. One sentence takes 0.3 to 1 s.
- Speak replies to typed requests too. Do not speak errors and notes.
- **Bangla** sentences (in Bangla letters) are spoken by Sarvam, `bulbul:v3`, at 24,000 samples a second: girl `priya`, boy `shubh`. English goes to Kokoro as before. Without a Sarvam key, or in private mode, a Bangla sentence is shown but not said. The words of the sentence go to Sarvam. A sentence also ends at "।".

**Lessons:**
- Use sherpa-onnx **2.0.4 or newer**. Older ones contain espeak (GPL), which we cannot use. The Kokoro download has a folder for it; do not install it.
- `voice_process.rs` fits version 2.0.4 exactly. Check it before any upgrade, or it can crash.
- Without espeak, the voice knows only its word list, and **silently skips other words**. `words.rs` adds endings (also "copied" and "unpinned", where the spelling changes), reads numbers, splits unknown words in two, and has its own list of names, such as "Mikuda", "Figma" and "GitHub". All others are sounded out from their letters by `sounds.rs`; only what cannot be a word, such as "PDF" and "src", is spelled. If a name comes out wrong, add it to `OWN`.
- sherpa-onnx joins words written with "-" with no gap. So each sound has a word of its own in our list (`zq0`, `zq1`...), and any word can be given sound by sound.
- Supertonic 3 and Pocket TTS, also free and offline, were tried on 2026-12-19. The user liked Kokoro more.
- Windows has its own older copy of a library the voice needs. Load it so that the voice's own folder is searched first.

## 7. The talk key

- Ctrl+Space, can be changed. It needs Ctrl, Alt, Shift or Win, or that key is lost for every other program.
- Ask Windows for the key, so the app in front does not get it too. If another program has it, say so.
- Pressing it stops Mikuda talking. While held, the head swells with the voice.
- **Point and ask** (Mac, `look.md` 14): while Option is held for a mark the microphone is open as with the talk key. Nothing said is no mistake there: the small buttons show.
- **Early words:** in a pause while the key is held or after a tap, Whisper on this PC already writes down what was said. If you go on, that is thrown away. Nothing is asked or done before the request is over. Not with Sarvam: it would send the sound twice.

## 8. How to test

- Recordings through the whole path: name, no name, follow-up, noise, silence, echo.
- The rules need no sound: `heard.rs` tests them with text.
- **Only the user's real voice can finish this phase**: several turns, cutting in, a follow-up, and "bye". Computer-voice recordings worked in the old version, but names were misheard and words cut off with the user's real voice.

## 9. Voice ID (phase 11d)

Mikuda answers only to the user's voice. The rules are in section 12d of [safety.md](safety.md). Code: `src/voice/who.rs`, and `who_process.rs` and `seal.rs` in `src/system/windows`. Windows only for now.

- **Model:** 3D-Speaker CAM++, Chinese and English (Apache-2.0, 28 MB), run by the same sherpa-onnx library that speaks. It makes 192 numbers from a sentence. It runs in its own process, only while Voice ID is on or a voice is being learned, and takes about 60 MB.
- **Learning:** the user reads 6 sentences in Settings > Voice. Each needs 1.5 s of sound and must be like the ones before (0.40), or it is asked again; after 3 misses it begins again. Nothing read aloud becomes text or a request. It ends by Cancel, Esc twice, the talk key, a typed request, or a minute of nothing.
- **What is kept:** the middle of the 6, in `voice-id.txt`, locked to the Windows account (DPAPI). "Add a recording" reads 3 more sentences, for a cold or another microphone, and keeps their middle beside it, at most 4 in all. It must still be like the known voice (0.30).
- **Checking:** beside Whisper, on the same sound, without the quiet around it. 0.45 or more is the user, 0.35 to 0.45 is "not sure", less is somebody else. When Mikuda was talking at the same time, only what came after its own voice is checked, if that is 1.5 s or more.
- **"Hey Mikuda" alone** is not checked, as it is too short and does nothing. The request after it is. Another voice does not use up the user's turn.
- **No answer from the model in 5 s** counts as broken, so as no.
- **Said to a refused voice:** "I only answer to my user's voice" when it called Mikuda, nothing when it was talk in the room.
- A voice file that cannot be read, or a broken settings file beside a learned voice, leaves Voice ID on.
- "Forget everything" does not delete the voice, or a few words could turn Voice ID off.

Measured on 2026-12-19 with clean recordings of 26 people reading English (mini LibriSpeech), learned from 6 pieces of 3 s:

| Sentence | The user refused | Others taken |
|---|---|---|
| 1 s | 5.4% | 0.1% |
| 1.5 s | 0.9% | 0.3% |
| 2 s | 0% | 0.3% |
| 1.5 s, others talking behind | 4.1% | 0.2% |

A real room and microphone will probably do worse, and family can sound alike. One check takes 20 to 35 ms, less than Whisper needs. Three other models did worse: CAM++ and ResNet34 of WeSpeaker, and CAM++ trained on VoxCeleb only.

## 9a. Settings heard wrong (2026-12-25)

- "Team Mikuda" and the like count as a call: Whisper base.en writes them for "Hey Mikuda" in a room. Only with the name right after it.
- A short call that is no setting as it stands, and does not begin like another request, is listened to a second time with the settings' names as the hint. The second text is used only when it is a whole setting. One such sentence takes about 0.3 s more.
- What is left goes through a list of words Whisper often writes wrong (`MISHEARD` in `src/setting_words.rs`), also only when the whole sentence is then a setting.

## 10. Mac

Hearing and speaking. Code: `sound.rs`, `speaker.rs`, `library.rs`, `talk_key.rs` and `together.rs` in `src/system/mac`.

- **Microphone:** Audio Queues, which change the sound to 16,000 a second, one channel. An open microphone that gives nothing for 3 s counts as gone.
- **Permission:** macOS asks once, when the user clicks Allow in the setup or first holds the talk key. Only after that is Mikuda in the list in System Settings. Without permission macOS gives silence, so Mikuda checks first and says so.
- **Talk key:** Option+Space (`alt+space`), because Ctrl+Space changes the keyboard's language. macOS gives it only to Mikuda, and says when it is let go. It needs no permission.
- **Whisper:** its makers have no ready server for the Mac, so `installer/mac/whisper.sh` builds it from the source of b5907 and it is inside `Mikuda.app`. "Small and fast" does not need it.
- **Only the quick cores** are used. On an M1 with all 8 a sentence took 9 s; with the 4 quick ones 0.5 to 0.6 s, with other programs busy.
- Whisper ends with Mikuda, even if Mikuda is killed: a small shell waits at a pipe that closes with us.
- **Voice:** the same Kokoro files and voice process as on Windows (`src/system/voice_process.rs`), with sherpa-onnx's library for both kinds of Mac (21 MB). On an M1 it is ready in 4 to 6 s, then a short sentence takes 0.4 to 1.9 s, with up to 500 MB of memory.
- **Without the voice files it still hears.** Answers are only shown then, and "Speak answers" cannot be switched on; it says why, with Download beside it. After the download it speaks without a new start.
- **Speakers:** Audio Queues, 120 ms ahead, open only while there is something to say. A cut closes them, which also drops what the device holds.
- **Not built:** Voice ID. "Hey Mikuda" can be switched on, but was not tried.
