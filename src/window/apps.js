/* Connections, the people book, and what waits to be sent. */
const appsPage = (() => {
  let got = null, poll = null, open = "", asked = null;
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

  function appCard(app) {
    const card = el("div", "card");
    const head = el("div", "switch");
    const words = el("span", "grow");
    words.append(el("b", null, app.title), el("br"), el("span", "quiet small", app.reads));
    const right = el("div", "row");
    if (app.signing) {
      right.append(el("span", "quiet small", "Waiting for your browser"), stopButton(() => act("app-stop")));
    } else if (app.on) {
      right.append(stateMark("ok", "Connected"), sureButton("Disconnect", () => act("app-off", app.id)));
    } else if (app.sign === "browser" || (app.sign === "google" && got.google)) {
      right.append(smallButton("Connect", () => act("app-connect", { id: app.id, change: false }), "main"));
    } else if (app.sign === "key") {
      right.append(smallButton("Use a key", () => { open = open === app.id ? "" : app.id; draw(); }));
    }
    head.append(words, right);
    card.append(head);
    if (app.problem) { card.append(el("p", "state no", app.problem)); }
    if (app.sign === "key" && !app.on && open === app.id) {
      const steps = quiet("Make a key in the app, for reading only if you can, and paste it here. It is kept in the safe place of this computer.");
      const key = field("Paste the key", "", "password");
      if (app.id === "zapier") { steps.textContent = "At Zapier: add a server, choose Other, and choose to pick the actions yourself. Add only the actions you want. In its Settings, make an API token and paste it here. It is kept in the safe place of this computer."; }
      card.append(steps, smallButton("Open the page for it", () => act("app-help", app.id)), form([key], "Save", (value) => { key.value = ""; act("app-key", { id: app.id, key: value, change: false }); }));
    }
    if (app.on) { card.append(switchRow("May also make changes", app.changes, app.change, app.signing, (on) => act("app-change", { id: app.id, on }))); }
    return card;
  }

  function google(box) {
    if (got.google || !got.apps.some((app) => app.sign === "google")) { return; }
    const card = el("div", "card");
    card.append(el("p", null, "Google wants a small project of your own for Gmail, Calendar and Drive. It is free and you make it once:"));
    const list = el("ol", "learned");
    for (const step of ["Open console.cloud.google.com and make a new project.",
      "Turn on the Gmail API, the Google Calendar API and the Google Drive API.",
      "In the consent screen choose External, and add your own address as a test user.",
      "In Credentials make an OAuth client of the kind Desktop app.",
      "Copy its two names here."]) { list.append(el("li", null, step)); }
    const secret = field("Client secret", "", "password");
    card.append(list, form([field("Client ID"), secret], "Save", (client, value) => { secret.value = ""; act("app-google", { client, secret: value }); }),
      quiet("While the project is in testing, Google asks you to sign in again every 7 days."));
    box.append(el("h3", null, "First, for Google"), card);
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
    box.replaceChildren();
    const about = el("div", "card");
    about.append(el("p", null, "Mikuda can read your apps when you ask, and change things only where you allow it. Each key stays on this computer. Mail, calendar and files are never given to DeepSeek."));
    if (got.private) { about.append(el("p", "state no", "Private mode is on: no app is used.")); }
    box.append(about);
    google(box);
    box.append(el("h3", null, "Apps"));
    for (const app of got.apps) { box.append(appCard(app)); }
    const more = el("div", "card");
    more.append(switchRow("Follow-ups", "Once a day Mikuda looks for mails of yours with no answer, and for what you promised. At most 3 a day, in My day.", got.follow, !got.apps.some((app) => app.id === "gmail" && app.on), (on) => act("app-follow", on ? "on" : "off")));
    box.append(el("h3", null, "Mail"), more);
    powers(box);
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
    draw();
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
  return { load, waiting };
})();
