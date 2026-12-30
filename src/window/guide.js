/* The first setup: a talk, one question at a time, and Mikuda's voice says
   what to do. "Try as a new user" is the same with pretend downloads,
   permissions and sign-ins: it changes no setting. */
const setupGuide = (() => {
  const SAID = /*GUIDE-WORDS*/{};
  // What needs no permission comes first; an AI needs clicks that Mikuda can
  // see; talking waits for the voice, which comes meanwhile.
  const PARTS = [["hello", "name", "help", "job"], ["ears", "access"], ["brain", "sent"], ["test", "talk", "ask", "hands"], ["phone", "ready"]];
  const ORDER = PARTS.flat();
  const TITLES = {
    hello: "Hi, I'm Mikuda", name: "What should I call you?", help: "What takes too much of your time?", job: "Is there one job you do again and again?", ears: "My ears and my voice", access: "Let me help you", test: "Can I hear you?",
    talk: "Talk to me", ask: "Ask me something", hands: "I can use your computer", brain: "Choose a brain",
    sent: "What is sent", phone: "Do you want me on your phone too?", ready: "You are ready",
  };
  /* What is written under a title that already has the first half. */
  const REST = {
    hello: "I live on your computer, and I help you with your work. Which language do you speak?",
    name: "Nice to meet you.", help: "Pick all that fit.", job: "Tell me, and I will bring it to you at its time.",
    test: "Say anything, and watch the bars.", hands: "Press Start, take your hands off, and watch the pointer.",
    phone: "You can also do this later.", ready: "What shall we do first?",
  };
  let name = "", shown = false, fake = null, view = null, live = null, timer = null, ticks = 0;
  /* What the user takes with them from here: see `plan.rs`. */
  const HELPS = [
    { id: "mail", title: "Answer my mail", job: "check my mail every day at 9 am", picture: "M4 6.5h16v11H4zM4.5 7l7.5 6 7.5-6" },
    { id: "files", title: "Keep my files in order", job: "tidy my downloads every friday at 5 pm", picture: "M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z" },
    { id: "web", title: "Fill in forms and look things up", job: "check the news about my work every day at 8 am", picture: "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17M3.5 12h17M12 3.5c5 5 5 12 0 17M12 3.5c-5 5-5 12 0 17" },
    { id: "shop", title: "Look after my shop and orders", job: "check my new orders every day at 10 am", picture: "M4.5 10v9.5h15V10M3.5 9l2-5h13l2 5a2.8 2.8 0 0 1-5.6 0 2.8 2.8 0 0 1-5.8 0 2.8 2.8 0 0 1-5.6 0M10 19.5v-5h4v5" },
    { id: "posts", title: "Write posts and messages", job: "write a new post every monday at 10 am", picture: "M4 20l1-4.5L16 4.5l3.5 3.5L8.5 19z" },
    { id: "design", title: "Help with pictures and design", job: "collect new design ideas every monday at 9 am", picture: "M4 5.5h16v13H4zM4 16l5-5 4 4 2.5-2.5L20 17M15.5 9v.1" },
    { id: "day", title: "Plan my day", job: "plan my day every day at 8 am", picture: "M4 5.5h16V20H4zM4 10h16M8.5 3.5v4M15.5 3.5v4" },
  ];
  let plan = { name: "", helps: [], other: "", job: "" };
  /* The last answer, shown as it is in a talk: question, answer, and a word back. */
  let talked = null;
  let done = new Set(), past = [], muted = false, spoken = "", waiting = false;
  const player = new Audio();
  const wait = (time) => new Promise((then) => setTimeout(then, time));
  const inWords = (template, value) => (bangla && Object.hasOwn(bangla, template) ? bangla[template] : template).replace("{}", value);

  /* Its voice. The words are always on the screen too. */
  function say(line) {
    spoken = line;
    $("guidesay").textContent = REST[line] || SAID[line] || "";
    player.pause();
    if (muted) { return; }
    player.src = base + "clip/" + line + "?bn=" + (bangla ? 1 : 0);
    // Without a voice, or when the browser does not allow it: only the words.
    player.play().catch(() => {});
  }
  player.addEventListener("playing", () => $("setup").classList.add("talks"));
  for (const end of ["pause", "ended", "error"]) { player.addEventListener(end, () => $("setup").classList.remove("talks")); }
  function look(mood) { const to = base + "face/big-" + mood; if (!$("guideface").src.endsWith(to)) { $("guideface").src = to; } }

  /* Like change, but a no is not worth a word. Nothing in a try. */
  async function tell(what, body) {
    if (fake) { return false; }
    try { return (await fetch(base + what, { method: "POST", body: body || "", cache: "no-store" })).ok; } catch (_) { return false; }
  }
  /* The button changes under the hand: the second half of a double click must
     not press what it became. */
  let changedAt = 0;
  function main(label, then, off) {
    const button = $("setupnext");
    if (button.textContent !== label) { changedAt = Date.now(); }
    button.textContent = label;
    // An arrow only where it goes on.
    button.classList.toggle("alone", !!off || !label.startsWith("Continue"));
    button.disabled = !!off;
    button.hidden = !label;
    button.onclick = () => { if (Date.now() - changedAt > 500) { (then || next)(); } };
  }
  function skip(label) { $("setupskip").textContent = label || ""; $("setupskip").hidden = !label; $("setupskip").onclick = () => next(); }

  /* ---- What is there: the real thing, or the pretend one of a try. ---- */
  const TRY_SIZE = 519e6;
  function part(from, time) { return from ? Math.min(1, (Date.now() - from) / time) : 0; }
  function voice() {
    if (fake) {
      const at = part(fake.voice, 24000);
      return {
        here: at >= 1, can: true, size: "519 MB", problem: null,
        going: !!fake.voice && at < 1, got: at * TRY_SIZE, total: TRY_SIZE,
        pieces: [["voice", 371e6], ["hearing", 148e6]],
      };
    }
    const files = setup.voiceFiles, down = files && files.download;
    return {
      here: !files, can: !!files || setup.voice.ready, size: files ? files.size : "",
      problem: down ? down.problem : null, going: !!down && !down.problem,
      got: down ? down.got : 0, total: down ? down.total : files ? files.bytes : 0,
      pieces: files ? files.pieces : [],
    };
  }
  // The lessons need the real voice, also in a try.
  function canTalk() { return setup.voice.ready && voice().here; }
  const ACCESS = [
    ["microphone", "Microphone", "So I can hear you. Your voice becomes text on this computer.", "microphone-settings"],
    ["control", "Accessibility", "So I can click, type, and read the names of buttons.", "control-settings"],
    ["input", "Input Monitoring", "So I see your hands, and stop when you move.", "input-settings"],
    ["screen", "Screen Recording", "So I see what you work on. I record no video.", "screen-settings"],
  ];
  const claimed = new Set(), given = new Set(), passed = new Set();
  function allowed(which) {
    if (fake) {
      const at = fake.access[which];
      return !!at && Date.now() - at > 2600;
    }
    // macOS tells some of these only after a restart.
    return setup[which] !== false || claimed.has(which);
  }
  function needsRestart() {
    return fake ? !fake.away && Object.keys(fake.access).length > 0 : claimed.size > 0 || (given.has("input") && !setup.hands);
  }
  function ai(which) {
    if (fake) {
      const one = fake.ai[which] || (fake.ai[which] = {}), at = part(one.get, 9000);
      const signed = part(one.sign, 5000) >= 1;
      return {
        here: at >= 1, offered: true, signed, signing: !!one.sign && !signed, problem: null,
        download: one.get && at < 1 ? { got: at * 2e8, total: 2e8 } : null,
      };
    }
    return (view && view.ais && view.ais[which]) || null;
  }

  /* ---- The order. Talking waits until the voice is here. ---- */
  function fits(which) {
    if (which === "ears") { return voice().can && !voice().here; }
    if (which === "access") { return ACCESS.some(([one]) => !allowed(one)) || (fake && needsRestart()); }
    if (which === "test") { return setup.microphone !== null && allowed("microphone") && setup.microphone !== false; }
    if (which === "talk" || which === "ask") { return setup.microphone === true && canTalk(); }
    if (which === "hands") { return (setup.controlTest !== null || setup.acts) && ![setup.screen, setup.control, setup.input].includes(false); }
    if (which === "brain") { return setup.brains.length > 0; }
    if (which === "phone") { return !setup.private && setup.system !== "Linux"; }
    if (which === "sent") { return fake ? !!fake.cloud : mustAgree(); }
    return true;
  }
  /* An answer, for the talk above the next question. */
  function answer(words, back) { talked = { asked: TITLES[name], words, back: back || "" }; }
  /* The name in the bubble, as it is written now or as it is known. */
  function sayName(now) {
    const words = now != null ? now : plan.name || setup && !fake && setup.name || "";
    if ($("guidename").textContent !== words) { $("guidename").textContent = words; }
    $("guidesays").hidden = !words;
  }
  /* Kept as a note until the end. False when it cannot be kept. */
  async function notePlan(changes) {
    const wanted = Object.assign({}, plan, changes);
    if (!fake && await change("setup-plan", JSON.stringify(wanted)) == null) { return false; }
    plan = wanted;
    sayName();
    return true;
  }
  function next() {
    done.add(name);
    const later = ORDER.slice(ORDER.indexOf(name) + 1, -1).find((one) => !done.has(one) && fits(one));
    // What had to wait for the voice comes before the last screen.
    const late = ["talk", "ask"].find((one) => !done.has(one) && fits(one));
    past.push(name);
    go(later || late || "ready");
  }
  function go(to) {
    leave();
    name = to;
    $("setupnote").textContent = "";
    if (!setup.done) { tell("setup-step", to); }
    draw();
    clearTimeout(timer);
    tick();
  }
  function leave() {
    if (name === "test") { post0("mic-test", "stop"); }
    live = null;
    waiting = false;
  }
  // The microphone's bars change nothing, so a try has them too.
  async function post0(what, body) {
    try { return (await fetch(base + what, { method: "POST", body: body || "", cache: "no-store" })).ok; } catch (_) { return false; }
  }

  function draw() {
    const box = $("setupbody");
    box.replaceChildren();
    box.scrollTop = 0;
    const now = PARTS.findIndex((part) => part.includes(name));
    $("guidedots").replaceChildren(...PARTS.map((part, index) => {
      const dot = el("span", index === now ? "now" : index < now ? "done" : "");
      if (index === now) {
        const bar = el("i");
        bar.style.width = (part.indexOf(name) + 1) / part.length * 100 + "%";
        dot.append(bar);
      }
      return dot;
    }));
    $("guidescene").style.setProperty("--at", ORDER.indexOf(name) / (ORDER.length - 1));
    sayName();
    const thread = $("guidethread");
    thread.replaceChildren();
    if (talked) {
      thread.append(el("span", null, talked.asked), el("span", "you mine", talked.words));
      if (talked.back) { thread.append(el("span", null, talked.back)); }
      talked = null;
    }
    // It comes up again with each question.
    $("setupsheet").replaceChildren($("guidecolumn"));
    $("guidetitle").textContent = TITLES[name];
    $("guidetry").hidden = !fake;
    $("setupback").hidden = !past.length;
    look("idle");
    main("Continue");
    skip("Skip");
    SCREENS[name](box);
    if (live) { live(); }
  }

  /* Asks how things are, often while the bars move. */
  async function tick() {
    if (!shown) { return; }
    const mine = name;
    const ask = ["lesson=" + (name === "talk" || name === "ask" ? name : "none")];
    if (fake) { ask.push("try=1"); }
    if (name === "brain" && !fake) { ask.push("ais=1"); }
    const got = await get("guide?" + ask.join("&"));
    if (got) { view = got; }
    ticks += 1;
    if (name !== "test" ? ticks % 2 === 0 : ticks % 10 === 0) {
      const fresh = await get("setup");
      if (fresh && fresh.brains) {
        for (const [one] of ACCESS) { if (setup[one] === false && fresh[one]) { given.add(one); } }
        setup = fresh;
      }
    }
    if (!shown || mine !== name) { return; }
    // It never talks over the user.
    if (state === "listening" || state === "asking") { player.pause(); }
    if (live) { live(); }
    corner();
    clearTimeout(timer);
    timer = setTimeout(tick, name === "test" ? 120 : 500);
  }

  /* ---- Downloads ---- */
  const speeds = {};
  function left(id, got, total) {
    const now = Date.now(), seen = speeds[id] || (speeds[id] = []);
    if (seen.length && seen[seen.length - 1][1] > got) { seen.length = 0; }
    seen.push([now, got]);
    while (seen.length > 2 && now - seen[0][0] > 12000) { seen.shift(); }
    const [at, had] = seen[0];
    if (now - at < 2500 || got <= had) { return ""; }
    const time = (total - got) / ((got - had) / (now - at)) / 1000;
    return time < 50 ? "Less than a minute left" : inWords("About {} min left", Math.max(1, Math.round(time / 60)));
  }
  const megas = (bytes) => Math.round(bytes / 1e6);
  function loadBar(title, got, total, note) {
    const box = el("div", "gload" + (total && got >= total ? " done" : "")), row = el("div", "row"), bar = el("progress");
    bar.max = 1;
    bar.value = total ? got / total : 0;
    row.append(el("b", null, title), el("span", "quiet", megas(got) + " / " + megas(total) + " MB"));
    box.append(row, bar);
    if (note) { box.append(el("span", "quiet small", note)); }
    return box;
  }
  let pieces = null;
  function voiceBars(now) {
    const sum = (list) => list.reduce((all, [, size]) => all + size, 0);
    if (!pieces && now.pieces.length) { pieces = now.pieces; }
    const rest = left("voice", now.got, now.total);
    if (!pieces || Math.abs(sum(pieces) - now.total) > 1) { return [loadBar("Hearing and voice", now.got, now.total, rest)]; }
    const got = { hearing: 0, voice: 0 }, all = { hearing: 0, voice: 0 };
    let before = 0;
    for (const [kind, size] of pieces) {
      got[kind] += Math.max(0, Math.min(size, now.got - before));
      all[kind] += size;
      before += size;
    }
    const bars = [["voice", "Voice"], ["hearing", "Hearing"]].filter(([kind]) => all[kind]).map(([kind, title]) => loadBar(title, got[kind], all[kind]));
    if (rest) { bars.push(el("span", "quiet small", rest)); }
    return bars;
  }
  async function getVoice() {
    if (fake) { fake.voice = Date.now(); say("coming"); if (live) { live(); } return; }
    if (await change("voice-files", "start") != null) {
      say("coming");
      // Shown at once, not after the next look.
      setup = await get("setup") || setup;
      if (live) { live(); }
    }
  }
  async function stopVoice() {
    if (fake) { fake.voice = null; } else { await change("voice-files", "stop"); setup = await get("setup") || setup; }
    if (live) { live(); }
    corner();
  }
  let cornerDone = 0, wasGoing = false;
  function corner() {
    const box = $("guidecorner"), now = voice();
    if (wasGoing && now.here) { cornerDone = Date.now(); }
    wasGoing = now.going;
    const said = Date.now() - cornerDone < 5000;
    // The last screen has its own card for a voice that did not come.
    box.hidden = name === "ears" || !(now.going || (now.problem && name !== "ready") || said);
    if (box.hidden) { return; }
    box.replaceChildren();
    if (now.going) {
      const bar = el("progress");
      bar.max = 1;
      bar.value = now.total ? now.got / now.total : 0;
      box.append(el("span", null, "Getting my voice"), bar, el("span", "quiet", left("voice", now.got, now.total)));
    } else if (now.problem) {
      box.append(el("span", "state no", now.problem), smallButton("Try again", getVoice));
    } else { box.append(stateMark("ok", "My voice is here")); }
  }

  /* ---- The lessons in talking ---- */
  let lesson = null;
  function heard(line) {
    if (!shown || !lesson || (name !== "talk" && name !== "ask")) { return; }
    if (line.who === "you") { lesson.you.textContent = line.text; lesson.me.textContent = ""; }
    if (line.who === "mikuda") { lesson.me.textContent = line.text; lesson.said(line.text); }
  }
  function keyCaps() {
    const caps = el("div", "gkeys"), mac = setup.system === "Mac";
    const names = { alt: mac ? "⌥ Option" : "Alt", ctrl: mac ? "⌃ Control" : "Ctrl", shift: "⇧ Shift", win: mac ? "⌘ Command" : "Win", cmd: "⌘ Command", space: "Space" };
    for (const key of setup.voice.key.split("+")) { caps.append(el("kbd", null, names[key] || key.toUpperCase())); }
    return caps;
  }
  function lessonScreen(box, said) {
    const caps = keyCaps(), hint = el("p", "quiet gcenter", "Hold both keys, speak, and let go.");
    const card = el("div", "gcard");
    lesson = { you: el("div", "gsaid you"), me: el("div", "gsaid me"), said };
    card.append(lesson.you, lesson.me);
    box.append(caps, hint, card);
    main("Continue", null, true);
    live = () => {
      caps.classList.toggle("down", state === "listening");
      look(state === "listening" ? "listening" : state === "running" ? "thinking" : done.has(name) ? "done" : "idle");
      card.hidden = !lesson.you.textContent;
      hint.textContent = state === "listening" ? "I am listening…" : "Hold both keys, speak, and let go.";
    };
  }

  /* ---- The screens ---- */
  const SCREENS = {
    hello(box) {
      const picks = el("div", "gbig");
      for (const [id, title] of [["english", "English"], ["bangla", "বাংলা"]]) {
        const button = el("button", null, title);
        button.type = "button";
        button.setAttribute("aria-pressed", (id === "bangla") === !!bangla ? "true" : "false");
        button.addEventListener("click", async () => {
          if ((id === "bangla") !== !!bangla) {
            if (!fake && await change("language", id) == null) { return; }
            if (id === "bangla") {
              const got = await get("words?bn=1");
              if (got) { putInBangla(got.words); }
            } else if (fake) { bangla = null; } else { location.reload(); return; }
          }
          answer(title);
          next();
        });
        picks.append(button);
      }
      box.append(picks, el("p", "quiet gcenter small", "About three minutes. You can close this and go on later."));
      main("");
      skip("");
      say("hello");
    },

    name(box) {
      const form = el("form", "gline"), input = el("input", "mine");
      input.maxLength = 40;
      input.value = plan.name;
      input.placeholder = "Your name";
      input.setAttribute("aria-label", "Your name");
      input.autocomplete = "off";
      const keep = async () => {
        const own = input.value.trim();
        if (!own || !await notePlan({ name: own })) { return; }
        answer(own, inWords("Nice to meet you, {}.", own));
        next();
      };
      const write = () => {
        main("Continue", keep, !input.value.trim());
        sayName(input.value.trim());
      };
      form.addEventListener("submit", (event) => { event.preventDefault(); keep(); });
      input.addEventListener("input", write);
      form.append(icon("M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8M4.5 20a7.5 7.5 0 0 1 15 0"), input);
      box.append(form);
      write();
      say("name");
      setTimeout(() => input.focus(), 50);
    },

    help(box) {
      const list = el("div", "gpicks"), picked = new Set(plan.helps), form = el("label", "gline"), other = el("input", "mine");
      const write = () => main("Continue", keep, !picked.size && !other.value.trim());
      const keep = async () => {
        const helps = HELPS.filter((one) => picked.has(one.id));
        if (!await notePlan({ helps: helps.map((one) => one.id), other: other.value.trim() })) { return; }
        const said = helps.map((one) => bangla && bangla[one.title] || one.title);
        if (other.value.trim()) { said.push(other.value.trim()); }
        answer(said.join(", "), "Good. We will start with that.");
        next();
      };
      for (const one of HELPS) {
        const row = el("button", "gpick"), box = el("i");
        row.type = "button";
        row.setAttribute("role", "checkbox");
        row.setAttribute("aria-checked", picked.has(one.id) ? "true" : "false");
        box.append(icon("m5 12.5 4.5 4.5L19 7.5"));
        row.append(icon(one.picture), el("span", "grow", one.title), box);
        row.addEventListener("click", () => {
          if (!picked.delete(one.id)) { picked.add(one.id); }
          row.setAttribute("aria-checked", picked.has(one.id) ? "true" : "false");
          write();
        });
        list.append(row);
      }
      other.maxLength = 160;
      other.value = plan.other;
      other.placeholder = "Something else, in your words";
      other.setAttribute("aria-label", "Something else, in your words");
      other.addEventListener("input", write);
      form.append(icon("M4 20l1-4.5L16 4.5l3.5 3.5L8.5 19z"), other);
      box.append(list, form);
      write();
      say("help");
    },

    job(box) {
      const form = el("form", "gline"), input = el("input", "mine"), ideas = el("div", "gideas");
      input.maxLength = 160;
      input.value = plan.job;
      input.placeholder = "What, which days, and at what time";
      input.setAttribute("aria-label", "One job you do again and again");
      input.autocomplete = "off";
      const keep = async () => {
        const words = input.value.trim();
        if (!words || !await notePlan({ job: words })) { return; }
        answer(words, "I will tell you when it is time. I start nothing by myself.");
        next();
      };
      const write = () => main("Continue", keep, !input.value.trim());
      form.addEventListener("submit", (event) => { event.preventDefault(); keep(); });
      input.addEventListener("input", write);
      form.append(icon("M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17M12 7.5V12l3 2"), input);
      const fit = HELPS.filter((one) => plan.helps.includes(one.id));
      for (const one of (fit.length ? fit : HELPS.filter((one) => one.id === "mail" || one.id === "day")).slice(0, 4)) {
        const words = bangla && bangla[one.job] || one.job;
        ideas.append(smallButton(words, () => { input.value = words; write(); input.focus(); }));
      }
      box.append(form, ideas);
      write();
      skip("Not now");
      $("setupskip").onclick = async () => { if (!plan.job || await notePlan({ job: "" })) { next(); } };
      say("job");
    },

    ears(box) {
      const card = el("div", "gcard");
      box.append(card);
      say("ears");
      let was = "";
      live = () => {
        const now = voice();
        const kind = now.here ? "here" : now.going ? "going" : now.problem ? "problem" : "ask";
        if (kind !== was || kind === "going") {
          card.replaceChildren();
          if (kind === "going") {
            card.append(...voiceBars(now), smallButton("Cancel", stopVoice, "plain"));
          } else if (kind === "here") {
            card.append(stateMark("ok", "My voice is here"));
          } else {
            const row = el("div", "row"), words = el("div", "grow");
            words.append(el("b", null, "Hearing and voice"), el("br"), el("span", "quiet small", "Free. They stay on this computer, and every file is checked."));
            row.append(words, el("span", "quiet", now.size));
            card.append(row);
            if (now.problem) { card.append(el("span", "state no", now.problem)); }
          }
        }
        if (kind !== was) {
          if (kind === "going") { main("Continue while it downloads"); skip(""); look("working"); }
          else if (kind === "here") { main("Continue"); skip(""); look("done"); }
          else { main(kind === "problem" ? "Try again" : "Download", getVoice); skip("Later"); look("idle"); }
        }
        was = kind;
      };
    },

    access(box) {
      const chips = el("div", "gchips"), card = el("div", "gcard");
      box.append(chips, card);
      let was = null, opened = 0;
      live = () => {
        const needed = ACCESS.filter(([one]) => fake || setup[one] !== null);
        const now = needed.find(([one]) => !allowed(one) && !passed.has(one));
        chips.replaceChildren(...needed.map((one) => el("span", allowed(one[0]) ? "ok" : one === now ? "now" : "", one[1])));
        const id = now ? now[0] : needsRestart() ? "again" : "done";
        // It may be on in the list and still not count: say what helps.
        const stuck = id === was && opened && Date.now() - opened > 20000 && !card.querySelector(".gstuck");
        if (stuck && now && !fake) {
          const help = el("p", "quiet small gstuck", "Is it on in the list, and still nothing happens? Take Mikuda out of the list with the minus button, then press Open again.");
          card.append(help);
          if (id === "input" || id === "screen") {
            card.append(smallButton("It is on already", () => { claimed.add(id); live(); }));
          }
        }
        if (id === was) { return; }
        was = id;
        opened = 0;
        card.replaceChildren();
        if (id === "done") { next(); return; }
        if (id === "again") {
          say("again");
          card.append(el("p", "gcenter", "Your computer tells me what you allowed only when I start again. It takes a few seconds."));
          skip("");
          main("Start again", async () => {
            if (!fake) {
              await tell("setup-step", "access");
              if (await change("restart") != null) { away(); }
              return;
            }
            const cover = away();
            await wait(2500);
            cover.remove();
            fake.away = true;
            live();
          });
          return;
        }
        say(id);
        card.append(el("b", null, now[1]), el("p", "quiet", now[2]));
        if (id !== "microphone") {
          const list = el("div", "glist");
          for (const [app, look] of [["Calendar", "other"], ["Mikuda", "us"], ["Notes", "other"]]) {
            const row = el("div", look);
            row.append(el("span", null, app), el("i"));
            list.append(row);
          }
          card.append(list);
        }
        // Only this one; the others are still asked for.
        skip("Skip");
        $("setupskip").onclick = () => { passed.add(id); live(); };
        main(id === "microphone" ? "Allow" : "Open", async () => {
          opened = Date.now();
          if (fake) { fake.access[id] = Date.now(); main("One moment…", null, true); return; }
          await change(now[3]);
        });
      };
    },

    test(box) {
      const bars = el("div", "gbars"), line = el("p", "gcenter quiet", "Say: hello Mikuda");
      for (let i = 0; i < 24; i += 1) { bars.append(el("span")); }
      const card = el("div", "gcard");
      card.append(bars, line);
      const pick = el("select");
      pick.setAttribute("aria-label", "Microphone");
      pick.append(new Option("The usual microphone", ""));
      for (const mic of setup.voice.microphones || []) { pick.append(new Option(mic.name, mic.id)); }
      pick.value = setup.voice.microphone || "";
      pick.disabled = !!fake;
      const start = async () => { await post0("mic-test", "start"); begun = Date.now(); };
      pick.addEventListener("change", async () => { if (await change("microphone", pick.value) != null) { start(); } });
      const row = el("div", "row");
      row.append(el("span", "quiet small grow", "No bars? Choose another microphone."), pick);
      box.append(card);
      if ((setup.voice.microphones || []).length > 1) { box.append(row); }
      say("test");
      look("listening");
      let ok = false, begun = 0;
      start();
      main("Continue", null, true);
      live = () => {
        if (!view || !begun) { return; }
        view.bars.forEach((height, index) => { if (bars.children[index]) { bars.children[index].style.height = 9 + height * 92 + "px"; } });
        if (view.heard && !ok) {
          ok = true;
          bars.classList.add("heard");
          line.textContent = "I hear you well.";
          say("heard");
          look("done");
          main("Continue");
          skip("");
          const here = name;
          setTimeout(() => { if (shown && name === here && live) { next(); } }, 2600);
        }
        if (!ok && !view.listening && Date.now() - begun > 1500) {
          line.textContent = view.microphoneProblem || "I heard nothing yet.";
          main("Listen again", () => { main("Continue", null, true); line.textContent = "Say: hello Mikuda"; start(); });
        }
      };
    },

    talk(box) {
      const form = el("form", "row"), input = el("input", "grow"), keep = el("button", null, "Save");
      input.maxLength = 40;
      input.placeholder = "Your name";
      input.setAttribute("aria-label", "Your name");
      keep.type = "submit";
      form.hidden = true;
      form.append(el("span", "quiet small", "Did I write it right?"), input, keep);
      form.addEventListener("submit", async (event) => {
        event.preventDefault();
        const own = input.value.trim();
        if (own && await notePlan({ name: own }) && (fake || await change("my-name", own) != null)) { form.hidden = true; $("hello").textContent = "Hi, " + own + " 👋"; }
      });
      lessonScreen(box, (said) => {
        // "Hi, Rina! Nice to meet you."
        const got = said.match(/^(?:Hi|হাই), (.+?)! /);
        if (!got) { if (form.hidden) { form.hidden = false; } }
        // Already written before: nothing to correct.
        else if (got[1] === plan.name) { done.add("talk"); }
        else { done.add("talk"); notePlan({ name: got[1] }); input.value = got[1]; form.hidden = false; if (!fake) { $("hello").textContent = "Hi, " + got[1] + " 👋"; } }
        main("Continue");
        skip("");
      });
      box.append(form);
      const known = plan.name || (!fake && setup.name);
      // In a try nothing is kept, so there it asks for the name.
      say(known && !fake ? "greet" : "talk");
    },

    ask(box) {
      lessonScreen(box, () => { done.add("ask"); main("Continue"); skip(""); });
      box.append(el("p", "quiet small gcenter", "This needs no AI and no internet."));
      say("ask");
    },

    hands(box) {
      const list = el("div", "gcard gtodo"), under = el("div");
      const rows = ["Look at the list", "Move to the next line", "Stop when you say so"].map((words) => {
        const row = el("div");
        row.append(el("i"), el("span", null, words));
        list.append(row);
        return row;
      });
      box.append(list, under);
      say("hands");
      let was = "", began = false;
      const start = async () => {
        $("setupnote").textContent = "";
        // Where the lines are, as parts of the screen this window is on.
        const beside = (window.outerWidth - window.innerWidth) / 2, above = window.outerHeight - window.innerHeight - beside;
        const first = window.screenX >= 0 && window.screenX < screen.width && window.screenY >= 0 && window.screenY < screen.height;
        const from = first ? [0, 0] : [screen.availLeft || 0, screen.availTop || 0];
        const places = rows.map((row) => {
          const at = row.firstChild.getBoundingClientRect();
          return [(window.screenX + beside + at.left + at.width / 2 - from[0]) / screen.width, (window.screenY + above + at.top + at.height / 2 - from[1]) / screen.height];
        });
        const body = JSON.stringify({ places, try: !!fake });
        const answer = await fetch(base + "practice", { method: "POST", body, cache: "no-store" }).catch(() => null);
        if (!answer || !answer.ok) { $("setupnote").textContent = answer ? await answer.text() : "Mikuda does not answer."; return; }
        began = true;
        list.hidden = false;
        was = "";
        view = await get("guide?lesson=none") || view;
        live();
      };
      main("Start", start);
      live = () => {
        const now = view && view.practice;
        if (!began || !now) { return; }
        rows.forEach((row, index) => row.classList.toggle("ok", index < now.rows && (index < 2 || now.passed)));
        const kind = now.passed ? "passed" : now.problem ? "problem" : now.turn ? "turn" : "going";
        if (kind === was) { return; }
        was = kind;
        under.replaceChildren();
        if (kind === "going") { look("working"); skip(""); main("Watch the pointer", null, true); }
        if (kind === "turn") { under.append(el("p", "gturn", "Move your mouse now!")); look("asking"); say("turn"); }
        if (kind === "problem") { under.append(el("p", "state no", now.problem)); look("error"); main("Try again", start); skip("Skip"); }
        if (kind === "passed") {
          const facts = el("div", "gcard");
          for (const words of ["Touch the mouse or a key, and I pause.", "Press Esc twice, and I stop at once, from anywhere.", "Before I send, pay or delete, I ask. Only your own click is a yes."]) { facts.append(stateMark("ok", words)); }
          under.append(facts);
          list.hidden = true;
          look("done");
          say("boss");
          main("Continue");
          skip("");
        }
      };
    },

    brain(box) {
      const list = el("div", "gbrains");
      list.setAttribute("role", "radiogroup");
      list.setAttribute("aria-label", "Brain");
      box.append(list);
      say("brain");
      let chosen = "", drawn = "";
      const small = () => setup.local && setup.local.models.find((one) => !one.slow) || setup.local && setup.local.models[0];
      const rows = () => {
        const all = [
          { id: "claude-code", title: "Claude", about: "Uses your Claude plan. Very good at long work.", ai: true },
          { id: "codex", title: "ChatGPT", about: "Uses your ChatGPT plan.", ai: true },
          { id: "gemini-live", title: "Gemini", about: "A free amount each day, with a key from Google." },
        ];
        if (small() && (setup.local.engine.here || setup.local.engine.offered)) { all.push({ id: "local", title: "Free, on this computer", about: "Nothing leaves this computer. Slower, and for simple work." }); }
        all.push({ id: "more", title: "More", about: "OpenRouter, DeepSeek, Command Code, or your own server." });
        return all;
      };
      /* What the big button does for a row, and what the row shows. */
      const stand = (row) => {
        const saved = setup.brains.find((one) => one.name === row.id);
        if (row.ai) {
          const now = ai(row.id);
          if (!now) { return { mark: ["off", "One moment…"], off: true, label: "Continue" }; }
          if (now.download && !now.download.problem) { return { down: now.download, stop: () => fake ? delete fake.ai[row.id] : change("ai-stop", row.id), off: true, label: "Downloading…" }; }
          if (!now.here) {
            if (!now.offered) { return { mark: ["off", "Not on this system yet."], off: true, label: "Continue" }; }
            return { problem: now.download && now.download.problem, label: "Download", then: () => fake ? (fake.ai[row.id] = { get: Date.now() }) : change("ai-get", row.id) };
          }
          if (now.signing) { return { mark: ["no", "Waiting for your browser"], help: "Sign in on the page that opened, then come back here. I never see your password.", stop: () => fake ? delete fake.ai[row.id].sign : change("ai-stop", row.id), off: true, label: "Waiting…" }; }
          if (now.signed === null) { return { mark: ["off", "One moment…"], off: true, label: "Continue" }; }
          if (!now.signed) { return { mark: ["off", "Downloaded"], problem: now.problem, label: "Connect", then: () => fake ? (fake.ai[row.id].sign = Date.now()) : change("ai-connect", row.id) }; }
          return { mark: ["ok", "Connected"], label: "Continue", then: () => take(row.id, true) };
        }
        if (row.id === "gemini-live") {
          if (setup.keys.gemini && !fake) { return { mark: ["ok", "Connected"], label: "Continue", then: () => take(row.id, true), problem: saved && saved.problem }; }
          return { key: true, help: "Make a free key at aistudio.google.com, and paste it here. Google may learn from what you send on the free amount.", off: !fake, label: "Continue", then: () => take(row.id, true) };
        }
        if (row.id === "local") {
          const model = small();
          if (fake) {
            const now = ai("local");
            return now.download ? { down: now.download, off: true, label: "Downloading…" } : now.here ? { mark: ["ok", "Ready"], label: "Continue", then: () => take("local", false) } : { note: model.size, label: "Download", then: () => (fake.ai.local = { get: Date.now() }) };
          }
          const down = model.download || (!setup.local.engine.here && setup.local.engine.download);
          if (down && !down.problem) { return { down, stop: () => change("local-stop", model.id), off: true, label: "Downloading…" }; }
          if (model.here && setup.local.engine.here) { return { mark: ["ok", "Ready"], label: "Continue", then: async () => { if (await change("local-use", model.id) != null) { await fresh(); next(); } } }; }
          return { note: model.size, problem: down && down.problem, label: "Download", then: () => change("local-download", model.id) };
        }
        return { label: "Open Settings", off: !!fake, help: fake ? "Settings are not part of the try." : "", then: () => aside("brains") };
      };
      const fresh = async () => { setup = await get("setup") || setup; };
      const take = async (which, cloud) => {
        if (!fake && await change("brain", which) == null) { return; }
        if (fake) { fake.cloud = cloud ? which : null; } else { await fresh(); }
        answer(rows().find((row) => row.id === which).title, "Connected");
        next();
      };
      live = () => {
        if (!chosen) {
          const now = chosenBrain();
          const ready = ["claude-code", "codex"].find((one) => { const is = ai(one); return is && is.signed; });
          chosen = now && !fake && rows().some((row) => row.id === now.name) ? now.name : now && !fake && now.name.startsWith("local ") ? "local" : ready || "";
        }
        const all = rows().map((row) => [row, stand(row)]);
        // Drawn again only when something changed, so a half-typed key stays.
        const now = JSON.stringify([chosen, all.map(([row, is]) => [row.id, is])]);
        if (now === drawn) { return; }
        drawn = now;
        list.replaceChildren();
        for (const [row, is] of all) {
          const on = row.id === chosen, card = el("button", "gbrain"), words = el("span", "grow");
          card.type = "button";
          card.setAttribute("role", "radio");
          card.setAttribute("aria-checked", on ? "true" : "false");
          words.append(el("b", null, row.title), el("span", "quiet small", row.about));
          card.append(words);
          if (is.mark) { card.append(stateMark(...is.mark)); } else if (is.note) { card.append(el("span", "quiet small", is.note)); }
          card.addEventListener("click", () => { chosen = row.id; live(); });
          list.append(card);
          if (is.down) {
            const bar = loadBar(row.title, is.down.got, is.down.total, left(row.id, is.down.got, is.down.total));
            if (is.stop) { bar.append(smallButton("Cancel", async () => { await is.stop(); await fresh(); live(); }, "plain")); }
            list.append(bar);
          }
          if (!on) { continue; }
          if (is.help) { list.append(el("p", "quiet small", is.help)); }
          if (is.problem) { list.append(el("p", "state no", is.problem)); }
          if (is.key && !fake) { list.append(keyRow("gemini")); }
          if (is.stop && !is.down) { list.append(smallButton("Cancel", async () => { await is.stop(); live(); })); }
          main(is.label, async () => {
            // Shown at once, not after the next look.
            if (is.then) { await is.then(); }
            if (name === "brain") { view = fake ? view : await get("guide?lesson=none&ais=1") || view; await fresh(); if (name === "brain" && live) { live(); } }
          }, is.off);
        }
        if (!chosen) { main("Continue", null, true); }
        look(all.some(([, is]) => is.down) ? "working" : "thinking");
      };
      skip("Later");
    },

    sent(box) {
      const which = fake ? fake.cloud : null;
      const brain = which ? setup.brains.find((one) => one.name === which) : chosenBrain();
      const card = el("div", "gcard"), facts = el("dl", "facts2");
      for (const [title, value] of [
        ["What", brain ? brain.data : ""],
        ["When", "Only while a task you asked for runs. Nothing is sent between tasks."],
        ["To whom", brain ? brain.title : ""],
        ["Never", "Your voice: it becomes text on this computer first. Your history, saved steps, settings and keys."],
      ]) { facts.append(el("dt", null, title), el("dd", null, value)); }
      card.append(facts);
      box.append(card, el("p", "quiet small gcenter", "The brain sees the window in front of you, so it can help in any app. Never the windows beside it."));
      say("sent");
      skip("");
      main("I understand", async () => {
        if (fake || await change("shared", "screen") != null) { setup = await get("setup") || setup; next(); }
      });
    },

    phone(box) {
      const card = el("div", "gcard");
      card.append(el("p", null, "Write to me from anywhere, and see what I do. It goes through your own free cloud, and only you have the key."),
        el("p", "quiet small", "You need a free Cloudflare account and an Android phone. It takes a few minutes."));
      box.append(card);
      say("phone");
      const open = smallButton("Set it up now", () => aside("cloud"));
      open.disabled = !!fake;
      card.append(open);
      if (fake) { card.append(el("p", "quiet small", "Settings are not part of the try.")); }
      skip("");
    },

    ready(box) {
      const tasks = el("div", "gtasks"), brain = fake ? fake.cloud : chosenBrain() && !chosenBrain().problem;
      const STAR = "m12 3.5 2.6 5.4 5.9.8-4.3 4.1 1 5.9-5.2-2.8-5.2 2.8 1-5.9L3.5 9.7l5.9-.8z";
      for (const words of ["Open the calculator", "Remind me in 10 minutes to drink water", brain ? "Show me how to make the text on my screen bigger" : "What day is it?"]) {
        const button = el("button", "gtask");
        button.type = "button";
        button.append(icon(STAR), el("span", null, words));
        button.addEventListener("click", () => finish(words));
        tasks.append(button);
      }
      const keeps = [plan.name && ["Your name", plan.name], (plan.helps.length || plan.other) && ["I help with", HELPS.filter((one) => plan.helps.includes(one.id)).map((one) => bangla && bangla[one.title] || one.title).concat(plan.other || []).join(", ")], plan.job && ["Your job", plan.job]].filter(Boolean);
      if (keeps.length) {
        const card = el("div", "gcard"), facts = el("dl", "facts2");
        for (const [title, words] of keeps) { facts.append(el("dt", null, title), el("dd", "mine", words)); }
        card.append(el("b", null, "I will remember this"), facts, el("span", "quiet small", "You can change it at any time in Settings and in the Planner."));
        box.append(card);
      }
      box.append(tasks);
      if (!fake) {
        const card = el("div", "gcard");
        if (setup.startup !== null) {
          const row = switchRow("Start with the computer", "Mikuda opens when you sign in.", setup.startup, false, async () => {
            const on = row.lastChild.getAttribute("aria-checked") !== "true";
            if (await change("startup", on ? "on" : "off") != null) { row.lastChild.setAttribute("aria-checked", on ? "true" : "false"); }
          });
          card.append(row);
        }
        if (setup.news.offered) {
          const row = switchRow("Tell me about a new version", "Once a day Mikuda asks GitHub for the newest number. Nothing about you is sent. It installs only when you click. Not in private mode.", setup.news.on, false, async () => {
            const on = row.lastChild.getAttribute("aria-checked") !== "true";
            if (await change("news-on", on ? "on" : "off") != null) { row.lastChild.setAttribute("aria-checked", on ? "true" : "false"); }
          });
          card.append(row);
        }
        if (card.childNodes.length) { box.append(card); }
      }
      // Nobody ends the setup without the voice and does not know it.
      const card = el("div", "gcard");
      card.hidden = true;
      box.prepend(card);
      let was = "";
      live = () => {
        const now = voice();
        const kind = now.here || !now.can ? "" : now.going ? "going" : "gone";
        if (kind !== was || (kind === "gone" && card.dataset.problem !== (now.problem || ""))) {
          card.replaceChildren();
          card.hidden = !kind;
          card.dataset.problem = now.problem || "";
          if (kind === "going") {
            card.append(el("span", "quiet small", "My voice is still on its way. You can write to me until it is here."));
          } else if (kind === "gone") {
            const row = el("div", "row"), words = el("div", "grow");
            words.append(el("b", null, "I cannot hear or speak yet"), " ", el("span", "quiet small", now.size), el("br"),
              el("span", "quiet small", "My voice is not on this computer. Without it you can only write to me."));
            row.append(words, smallButton("Download", getVoice, "main"));
            card.append(row);
            if (now.problem) { card.append(el("span", "state no", now.problem)); }
          }
          main(fake ? "End the try" : kind === "gone" ? "Finish without my voice" : "Finish", () => finish(""));
        }
        was = kind;
        // It came while this screen was open.
        if (!fake && !done.has("talk") && fits("talk") && !waiting) { waiting = true; box.prepend(smallButton("My voice is here: try it now", () => go("talk"), "main")); }
      };
      look("done");
      say("ready");
      skip("");
      main(fake ? "End the try" : "Finish", () => finish(""));
    },
  };

  /* Mikuda is closed for a moment; its page comes back with it. */
  function away() {
    const cover = el("div", null, "I will be right back…");
    cover.id = "guideaway";
    $("setup").append(cover);
    return cover;
  }
  async function finish(words) {
    if (fake) { close(); return; }
    if (await change("setup-done") == null) { return; }
    if (plan.name) { $("hello").textContent = "Hi, " + plan.name + " 👋"; }
    shut();
    if (words) { ask(words); } else { $("text").focus(); }
  }
  /* Settings over the guide, and back to the same screen when they close. */
  function aside(which) {
    $("setup").classList.remove("shown");
    shown = false;
    openSettings(which);
    $("closeprefs").hidden = false;
    const watch = setInterval(async () => {
      if ($("prefs").classList.contains("shown")) { return; }
      clearInterval(watch);
      $("closeprefs").hidden = true;
      setup = await get("setup") || setup;
      shown = true;
      $("setup").classList.add("shown");
      draw();
      tick();
    }, 400);
  }
  function shut() {
    leave();
    name = "";
    shown = false;
    clearTimeout(timer);
    player.pause();
    get("guide?closed=1");
    $("setup").classList.remove("shown");
  }
  function close() {
    const tried = !!fake;
    shut();
    // The try leaves nothing behind, also not its language.
    if (tried) { location.reload(); }
  }
  async function open(asTry) {
    closeSettings();
    if (shown) { shut(); }
    const got = await get("setup");
    if (got) { setup = got; }
    if (!setup) { return; }
    fake = asTry ? { voice: null, access: {}, ai: {}, cloud: null, away: false } : null;
    past = [];
    pieces = null;
    talked = null;
    plan = Object.assign({ name: fake ? "" : setup.name || "", helps: [], other: "", job: "" }, fake ? null : setup.plan);
    claimed.clear();
    given.clear();
    passed.clear();
    done = new Set();
    let to = "hello";
    // Closed in the middle, or started again for a permission: go on there.
    if (!fake && !setup.done && ORDER.includes(setup.step)) {
      to = setup.step;
      ORDER.slice(0, ORDER.indexOf(to)).forEach((one) => { if (one !== "talk" && one !== "ask") { done.add(one); } });
    }
    shown = true;
    $("setup").classList.add("shown");
    $("setupsheet").focus();
    if (to !== "hello" && to !== "ready" && !fits(to)) { name = to; next(); past = []; $("setupback").hidden = true; } else { go(to); }
  }
  $("setupback").addEventListener("click", () => { const to = past.pop(); if (to) { done.delete(to); go(to); } });
  $("guideclose").addEventListener("click", close);
  $("guidemute").addEventListener("click", () => {
    muted = !muted;
    $("guidemute").textContent = muted ? "Sound on" : "Sound off";
    if (muted) { player.pause(); } else if (spoken) { say(spoken); }
  });
  return { open, close, heard, shown: () => shown };
})();
const openSetup = () => setupGuide.open(false);
