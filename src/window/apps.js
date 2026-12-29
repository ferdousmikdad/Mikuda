/* The apps, the people book, and what waits to be sent. */
const appsPage = (() => {
  let got = null, poll = null, open = "", asked = null, wait = "", stage = "", step = 0, trouble = "", busy = false, seen = "", only = "", find = null;
  const quiet = (text) => el("p", "quiet small", text);
  const act = async (what, body) => {
    const said = await change(what, typeof body === "string" || !body ? body : JSON.stringify(body));
    if (said != null) { await load(); }
    return said;
  };
  function field(label, value, kind) {
    const input = el("input");
    input.type = kind || "text";
    input.value = value || "";
    input.placeholder = label;
    input.autocomplete = "off";
    input.spellcheck = false;
    input.setAttribute("aria-label", label);
    return input;
  }
  function form(inputs, label, then) {
    const row = el("div", "keyrow");
    const save = smallButton(label, () => then(...inputs.map((one) => one.value.trim())), "main");
    row.append(...inputs, save);
    return row;
  }

  const known = (id) => {
    if (id !== "google") { return got.apps.find((app) => app.id === id); }
    const all = got.apps.filter((app) => app.sign === "google");
    return { id, title: "Google", reads: "Gmail, Calendar and Drive with one sign-in.", sign: "google", on: all.some((app) => app.on),
      signing: all.some((app) => app.signing), problem: (all.find((app) => app.problem) || {}).problem };
  };
  const words = (app) => (app.title + " " + app.reads + " " + app.group + " " + app.id).toLowerCase();
  /* What to say first, once it is connected. */
  function first(app) {
    if (document.documentElement.lang === "bn") { return { google: "আমার মেইল দেখো", gmail: "আমার মেইল দেখো", calendar: "আজ ক্যালেন্ডারে কী আছে", drive: "ড্রাইভে লোগো খুঁজে দাও" }[app.id] || "আমার " + app.title + "-এ নতুন কী আছে"; }
    return { google: "check my mail", gmail: "check my mail", calendar: "what is on my calendar today", drive: "find the price list in my drive" }[app.id] || "what is new in my " + app.title;
  }
  function tile(app) { return el("span", "apptile", [...app.title][0].toUpperCase()); }

  /* One button for every app, and one small window for all that follows. */
  function begin(app) {
    wait = app.id;
    trouble = "";
    step = 0;
    stage = app.sign === "key" ? "key" : app.sign === "google" && !got.google ? "file" : "";
    if (stage) { waitFor(); } else { connect(app); }
  }
  async function connect(app) {
    wait = app.id;
    stage = "opening";
    trouble = "";
    waitFor();
    const said = await act("app-connect", { id: app.id, change: false });
    if (wait !== app.id) { if (said != null) { act("app-stop"); } return; }
    stage = "";
    if (said == null) { trouble = lastNo(); }
    waitFor();
  }
  function appCard(app) {
    const card = el("div", "appcard" + (app.on ? " on" : ""));
    const said = el("span", "grow");
    said.append(el("b", app.sign === "own" ? "mine" : null, app.title), el("span", "quiet small", app.reads));
    const right = el("div", "row");
    if (app.free) {
      right.append(el("span", "quiet small", "Ready"));
    } else if (app.signing) {
      right.append(smallButton("Waiting…", () => { wait = app.id; stage = trouble = ""; waitFor(); }));
    } else if (app.on) {
      right.append(stateMark("ok", "Connected"));
    } else {
      right.append(smallButton("Connect", () => begin(app)));
    }
    card.append(tile(app), said, right);
    if (app.problem) { card.append(el("p", "state no", app.problem)); }
    if (app.server) { card.append(el("p", "quiet small mine", app.server)); }
    if (app.sign === "own" && !app.on && !app.signing) {
      const row = el("div", "row more");
      row.append(smallButton("Use a key", () => { begin(app); stage = "key"; waitFor(); }), sureButton("Remove", () => act("app-drop", app.id)));
      card.append(row);
    }
    if (app.on) {
      const more = el("div", "more");
      if (app.looks) { more.append(quiet(app.changes)); }
      else { more.append(switchRow("May also make changes", app.changes, app.change, app.signing, (on) => { if (on) { wait = app.id; stage = trouble = ""; } act("app-change", { id: app.id, on }).then(waitFor); })); }
      const row = el("div", "row");
      row.append(sureButton("Disconnect", () => act("app-off", app.id)));
      if (app.sign === "own") { row.append(sureButton("Remove", () => act("app-drop", app.id))); }
      more.append(row);
      card.append(more);
    }
    return card;
  }

  /* The window that waits for the browser, and says how it ended. */
  function waitFor() {
    const box = $("appwait"), app = wait && got && known(wait);
    if (!app) { wait = stage = trouble = ""; box.classList.remove("shown"); return; }
    const sheet = box.querySelector(".sheet");
    const shut = () => { wait = ""; waitFor(); };
    const pair = el("div", "pair" + (app.signing || stage === "opening" ? " goes" : app.on && !app.problem ? " done" : ""));
    pair.append(mikudaTile(), el("span", "between"), tile(app));
    sheet.replaceChildren(pair, el("h2", app.sign === "own" ? "mine" : null, app.title));
    const row = el("div", "row");
    if (stage === "key" && !app.on) {
      askKey(app, sheet, row, shut);
    } else if (stage === "file") {
      askFile(app, sheet, row, shut);
    } else if (app.signing || stage === "opening") {
      sheet.append(el("p", null, "Waiting for your browser"), quiet("Choose your account on the page that opened, then come back here. I never see your password."));
      const link = field("Its page", got.page || "");
      link.readOnly = true;
      const copy = smallButton("Copy the link", () => { link.select(); document.execCommand("copy"); copy.textContent = "Copied"; });
      copy.disabled = !got.page;
      sheet.append(link);
      row.append(copy, smallButton("Open it again", () => act("app-again")), smallButton("Cancel", () => { wait = ""; act("app-stop").then(waitFor); }));
    } else if (app.on && !app.problem && !trouble) {
      const say = first(app);
      sheet.append(stateMark("ok", "Connected"), quiet("Now you can say:"), el("p", "trysay", "“" + say + "”"));
      row.append(smallButton("Put it in the message box", () => { shut(); closeSettings(); go("chats"); $("text").value = say; $("text").dispatchEvent(new Event("input")); $("text").focus(); }, "main"), smallButton("Close", shut));
    } else {
      sheet.append(stateMark("no", "Not connected"), quiet(trouble || app.problem || "Nothing was changed."));
      if (app.sign === "google" && got.google_own) { row.append(smallButton("Use another Google file", () => { stage = "file"; step = 0; trouble = ""; waitFor(); })); }
      if (app.sign !== "key") { row.append(smallButton("Try again", () => connect(app), "main")); }
      row.append(smallButton("Close", shut));
    }
    sheet.append(row);
    if (!box.classList.contains("shown")) { box.classList.add("shown"); const main = row.querySelector("button"); if (main) { main.focus(); } }
  }

  /* Why it was refused, said in the small window and not also behind it. */
  function lastNo() {
    const why = $("depnote").textContent;
    $("depnote").textContent = "";
    return why;
  }
  function mikudaTile() {
    const own = el("span", "apptile own");
    const face = el("img");
    face.src = base + "face/bare-idle";
    face.alt = "";
    own.append(face);
    return own;
  }
  /* A key instead of a sign-in, for the few apps that want one. */
  function askKey(app, sheet, row, shut) {
    const key = field("Paste the key", "", "password");
    const go = smallButton("Connect", async () => {
      if (busy) { return; }
      busy = go.disabled = true;
      const said = await act("app-key", { id: app.id, key: key.value.trim(), change: false });
      busy = false;
      if (wait !== app.id) { return; }
      trouble = said == null ? lastNo() : "";
      if (said != null) { stage = ""; }
      waitFor();
    }, "main");
    key.addEventListener("keydown", (event) => { if (event.key === "Enter") { go.click(); } });
    sheet.append(quiet(app.id === "zapier"
      ? "At Zapier: add a server, choose Other, and choose to pick the actions yourself. Add only the actions you want. In its Settings, make an API token and paste it here. It is kept in the safe place of this computer."
      : "Make a key in the app, for reading only if you can, and paste it here. It is kept in the safe place of this computer."), key);
    if (trouble) { sheet.append(el("p", "state no", trouble)); }
    if (app.help) { row.append(smallButton("Open the page for it", () => act("app-help", app.id))); }
    row.append(smallButton("Cancel", shut), go);
  }
  /* Google lets in only a program it knows. The file that says so is given
     once; the sign-in begins right after it. */
  const STEPS = [["Make a project. Any name is fine.", "project"],
    ["Turn on Gmail, Calendar and Drive: press Next, then Enable.", "services"],
    ["Name it Mikuda, and choose External.", "name"],
    ["Press Publish app. Without it Google asks you to sign in again every 7 days.", "audience"],
    ["Make a client of the kind Desktop app, and press Download JSON. That is the file.", "client"]];
  function askFile(app, sheet, row, shut) {
    const pick = el("input");
    pick.type = "file";
    pick.accept = ".json,application/json";
    pick.hidden = true;
    pick.addEventListener("change", async () => {
      const file = pick.files[0];
      if (!file || busy) { return; }
      busy = true;
      const text = file.size < 20000 ? await file.text() : "";
      const said = await act("app-google", { client: text, secret: "" });
      busy = false;
      if (wait !== app.id) { return; }
      if (said != null) { connect(app); return; }
      trouble = "That is not the file Google gives for a Desktop app.";
      waitFor();
    });
    const choose = (kind) => smallButton("Choose the file", () => pick.click(), kind);
    if (!step) {
      sheet.append(el("p", null, "Only the first time: give me Mikuda's Google file."),
        quiet("Google lets in only programs it knows. After this you just choose your account."));
      row.append(smallButton("I have no file", () => { step = 1; trouble = ""; waitFor(); }), smallButton("Cancel", shut), choose("main"));
    } else {
      const [text, page] = STEPS[step - 1], last = step === STEPS.length;
      const dots = el("div", "steps");
      dots.append(...STEPS.map((_, at) => el("i", at < step ? "on" : null)));
      sheet.append(dots, el("p", null, text), smallButton("Open the page", () => act("app-google-page", page), last ? "" : "main"));
      row.append(smallButton("Back", () => { step -= 1; trouble = ""; waitFor(); }), last ? choose("main") : smallButton("Next", () => { step += 1; waitFor(); }));
    }
    if (trouble) { sheet.append(el("p", "state no", trouble)); }
    sheet.append(pick);
  }

  function chips() {
    const row = el("div", "chips");
    const on = got.apps.some((app) => app.on);
    for (const name of ["", ...(on ? ["Connected"] : []), ...got.groups]) {
      const chip = smallButton(name || "All", () => { only = name; draw(); });
      chip.setAttribute("aria-pressed", only === name ? "true" : "false");
      row.append(chip);
    }
    return row;
  }
  function apps(box) {
    const looks = find.value.trim().toLowerCase();
    const fits = (app) => (!looks || words(app).includes(looks) || (app.on && "connected".includes(looks)));
    const section = (title, all) => {
      if (!all.length) { return; }
      const grid = el("div", "appgrid");
      grid.append(...all.map(appCard));
      box.append(el("h3", null, title), grid);
    };
    const shown = got.apps.filter(fits), own = shown.filter((app) => app.sign === "own");
    if (!only || only === "Connected") { section("Connected", shown.filter((app) => app.on)); }
    if (only === "Connected") { return; }
    for (const group of got.groups) {
      if (only && only !== group) { continue; }
      const some = shown.filter((app) => app.group === group && !app.on);
      section(group, some);
      if (group === "Google" && some.length) { box.lastElementChild.prepend(appCard({ ...known("google"), on: false, problem: null })); }
      if (group === "Google" && only === group && got.google_own) {
        box.append(smallButton("Use another Google file", () => { wait = "google"; stage = "file"; step = 0; trouble = ""; waitFor(); }));
      }
    }
    if (!only || only === "Other apps") {
      section("Your own apps", own.filter((app) => !app.on));
      if (!looks) { add(box); }
    }
    if (looks && !shown.length) {
      box.append(quiet("No app of that name here. Zapier reaches many more, or add it below by its address."));
      add(box);
    }
  }
  function add(box) {
    const card = el("div", "card");
    card.append(el("p", null, "An app that is not in the list: add the address of its server for assistants (MCP). The app's own help pages name it. Mikuda looks there only when you ask, and every change waits for your yes."),
      form([field("Its name"), field("https://…")], "Add", async (title, server) => { if (await act("app-add", { title, server }) != null) { find.value = ""; only = ""; draw(); } }),
      quiet("Add only a server you trust: it sees what you ask it."));
    box.append(el("h3", null, "Add your own"), card);
  }

  function powers(box) {
    const card = el("div", "card");
    card.append(el("p", null, "Without a power, everything to others waits for your click. With one, Mikuda sends by itself what you asked for, only to the people you pick here. Paying and deleting always ask."));
    const people = got.people.filter((one) => !one.waits);
    const name = (id) => (people.find((one) => one.id === id) || { name: "?" }).name;
    for (const [app, title] of [["gmail", "Send mail"], ["whatsapp", "Open WhatsApp with the words"]]) {
      const now = got.powers.find((one) => one.app === app);
      const row = el("div", "switch");
      const words = el("span", "grow", title);
      words.append(el("br"));
      const right = el("div", "row");
      if (now) {
        const who = el("span", "quiet small mine", now.people.map(name).join(", ") + " · " + now.a_day);
        words.append(who);
        right.append(smallButton("End it", () => act("power-end", app), "danger plain small"));
      } else {
        words.append(el("span", "quiet small", "Off. Each one waits for your click."));
        right.append(smallButton("Give this power", () => { asked = null; open = open === app ? "" : app; draw(); }));
      }
      row.append(words, right);
      card.append(row);
      if (!now && open === app) { card.append(...give(app, people)); }
    }
    box.append(el("h3", null, "Powers"), card);
  }
  function give(app, people) {
    const can = people.filter((one) => app === "gmail" ? one.mail : one.phone);
    if (!can.length) { return [quiet("First add people with an address or a number in People.")]; }
    if (asked) {
      return [el("p", "mine", asked), smallButton("Yes, give this power", async () => { open = ""; asked = null; await act("power-give"); }, "main"),
        smallButton("No", () => { open = ""; asked = null; draw(); })];
    }
    const picks = can.map((one) => {
      const label = el("label", "row");
      const box = el("input");
      box.type = "checkbox";
      box.value = one.id;
      label.append(box, el("span", "mine", one.name));
      return label;
    });
    const most = field("At most a day", "20", "number");
    return [...picks, form([most], "Next", async (count) => {
      const chosen = picks.map((one) => one.querySelector("input")).filter((one) => one.checked).map((one) => one.value);
      const said = await change("power-ask", JSON.stringify({ app, people: chosen, a_day: Number(count) || 20 }));
      if (said) { asked = said; draw(); }
    })];
  }

  function draw() {
    const box = $("setapps");
    if (!got) { return; }
    if (!find) {
      // It stays while the rest is drawn again, so typing goes on.
      const label = el("label", "search appfind");
      find = field("Search apps");
      find.type = "search";
      find.addEventListener("input", draw);
      find.addEventListener("keydown", (event) => event.stopPropagation());
      label.append(icon("M17.5 11a6.5 6.5 0 1 1-13 0 6.5 6.5 0 0 1 13 0zM20 20l-4.2-4.2"), find);
      box.append(label, el("div", "stack"));
    }
    const list = box.lastElementChild;
    list.replaceChildren(chips());
    if (got.private) { list.append(el("p", "state no", "Private mode is on: no app is used.")); }
    apps(list);
    if (!only && !find.value.trim()) {
      const more = el("div", "card");
      more.append(switchRow("Follow-ups", "Once a day Mikuda looks for mails of yours with no answer, and for what you promised. At most 3 a day, in My day.", got.follow, !got.apps.some((app) => app.id === "gmail" && app.on), (on) => act("app-follow", on ? "on" : "off")));
      list.append(el("h3", null, "Mail"), more);
      powers(list);
      list.append(quiet("Mikuda can read your apps when you ask, and change things only where you allow it. Each key stays on this computer. Mail, calendar and files are never given to DeepSeek."));
    }
    people();
    $("setsecond").replaceChildren(switchRow("A second look", "Another AI answer checks posts, mails, plans and shared work before you see them. It costs a second answer.", got.second, false, (on) => act("app-second", on ? "on" : "off")));
  }

  function person(one) {
    const card = el("div", "card");
    const head = el("div", "switch");
    const words = el("span", "grow");
    words.append(el("b", "mine", one.name), el("br"), el("span", "quiet small mine", [one.mail, one.phone].filter(Boolean).join(" · ")));
    const right = el("div", "row");
    if (one.waits) { right.append(smallButton("Keep", () => act("person-keep", one.id), "main"), smallButton("Delete", () => act("person-drop", one.id))); }
    else { right.append(smallButton(open === one.id ? "Close" : "Open", () => { open = open === one.id ? "" : one.id; draw(); })); }
    head.append(words, right);
    card.append(head);
    if (one.waits) { card.append(quiet("Suggested, not used yet.")); return card; }
    for (const line of one.lines) {
      const row = el("div", "switch");
      row.append(el("span", "grow mine", line.text));
      const buttons = el("div", "row");
      if (line.waits) { buttons.append(smallButton("Keep", () => act("person-keep", line.id), "main")); }
      if (line.waits || open === one.id) { buttons.append(smallButton("Delete", () => act("person-drop", line.id))); }
      row.append(buttons);
      card.append(row);
    }
    if (open !== one.id) { return card; }
    const line = field("Add a line, like: Likes short mails");
    card.append(form([line], "Add", (text) => { if (text) { act("person-line", one.id + "\n" + text); } }), edit(one), sureButton("Delete this page", () => act("person-drop", one.id)));
    return card;
  }
  function edit(one) {
    const inputs = [field("Name", one.name), field("Other names, with commas", (one.also || []).join(", ")), field("Mail address", one.mail),
      field("WhatsApp number, like +880…", one.phone), field("How you write to them", one.style)];
    return form(inputs, "Save", async (name, also, mail, phone, style) => { if (await act("person-save", { id: one.id || "", name, also, mail, phone, style }) != null && !one.id) { open = ""; draw(); } });
  }
  function people() {
    const box = $("setpeople");
    box.replaceChildren();
    const about = el("div", "card");
    about.append(el("p", null, "The people you work with, so \"send Rafi the usual price list\" finds the right one. Mikuda only suggests; you keep or delete. It stays on this computer, in people.json."), edit({}));
    box.append(about);
    for (const one of got.people) { box.append(person(one)); }
  }

  async function load() {
    const fresh = await get("apps");
    if (!fresh) { return; }
    got = fresh;
    const now = JSON.stringify(fresh);
    // Drawn again only when something changed: the user may be typing.
    if (now !== seen || !find) { seen = now; draw(); if (wait) { waitFor(); } }
    clearTimeout(poll);
    if (got.apps.some((app) => app.signing)) { poll = setTimeout(load, 1500); }
  }

  /* One that waits in My day: every word of it, and the click. */
  function sending(one, again) {
    const item = el("div", "item");
    item.append(el("span", "what", one.to));
    for (const sub of [one.subject, one.file]) { if (sub) { item.append(el("span", "sub", sub)); } }
    const row = el("div", "itemrow");
    const drop = smallButton(one.state === "failed" ? "Seen" : "Do not send", async () => { if (await post("send-no", one.id)) { again(); } }, "danger plain small");
    if (one.state === "failed") {
      item.append(el("span", "sub", one.why));
      row.append(drop);
    } else {
      const words = el("textarea");
      words.value = one.words;
      words.readOnly = !one.changes;
      words.rows = Math.min(10, 1 + one.words.split("\n").length + Math.floor(one.words.length / 40));
      words.setAttribute("aria-label", "What is sent");
      item.append(words);
      const go = smallButton(one.app === "whatsapp" ? "Open in WhatsApp" : "Send", async () => {
        go.disabled = true;
        const said = one.changes && words.value !== one.words ? one.id + "\n" + words.value : one.id;
        await post("send-go", said);
        again();
      }, "small main");
      row.append(go, drop);
    }
    item.append(row);
    return item;
  }
  /* A part of a shared job: its text, and the user's computer or hands. */
  function partOf(one, again) {
    const item = el("div", "item");
    item.append(el("span", "what", one.what), el("span", "sub", one.work || ""));
    const words = el("textarea");
    words.value = one.result;
    words.readOnly = true;
    words.rows = Math.min(10, 2 + Math.floor(one.result.length / 40));
    words.setAttribute("aria-label", "What was made");
    item.append(words);
    for (const doubt of one.doubts) { item.append(el("span", "sub", doubt)); }
    const row = el("div", "itemrow");
    if (one.here) { row.append(smallButton("Make it on this computer", async () => { if (await post("part-go", one.id)) { again(); } }, "small main")); }
    row.append(smallButton("Done", async () => { if (await post("part-over", one.id)) { again(); } }, "small"));
    item.append(row);
    return item;
  }
  async function waiting(again) {
    const fresh = await get("apps");
    if (!fresh) { return []; }
    const out = fresh.out.filter((one) => one.state === "waits" || one.state === "failed").map((one) => sending(one, again));
    return [...out, ...fresh.parts.map((one) => partOf(one, again))];
  }
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && wait) { event.stopImmediatePropagation(); const app = known(wait); wait = ""; if (app && app.signing) { act("app-stop").then(waitFor); } else { waitFor(); } }
  }, true);
  return { load, waiting };
})();
