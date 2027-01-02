/* The user's own cloud and phone. */
const cloudPage = (() => {
  let got = null, poll = null, code = null, line = null, naming = null, more = false;
  const quiet = (text) => el("p", "quiet small", text);
  const act = async (what, body) => {
    const said = await change(what, typeof body === "string" || !body ? body : JSON.stringify(body));
    if (said != null) { await load(); }
    return said;
  };
  function input(label, kind) {
    const one = el("input");
    one.type = kind;
    one.placeholder = label;
    one.autocomplete = "off";
    one.spellcheck = false;
    one.setAttribute("aria-label", label);
    return one;
  }

  const six = (number) => number.slice(0, 3) + " " + number.slice(3);

  /* This computer comes into the bridge of another one. */
  function joining(box) {
    const card = el("div", "card");
    if (got.joining) {
      card.append(el("p", null, "Look at the other computer. It shows a number too. Click \"Let it in\" there only if it is this one:"),
        el("p", "bridgecode", six(got.joining)), stateMark("ok", "Waiting"), smallButton("Cancel", () => act("cloud-join-cancel")));
    } else {
      const text = input("name/abcd-efgh-jkmn-pqrs-tuvw-xyz2", "text");
      const row = el("div", "keyrow");
      row.append(text, smallButton("Join", () => act("cloud-join", text.value), "main"));
      card.append(el("p", null, "Your cloud is on another computer already? There open Settings, Phone and cloud, and click \"Add a computer\". Type here what it shows."), row,
        quiet("Only a code you made yourself. Your chats and tasks go to the cloud it belongs to."));
      if (got.problem && !got.there) { card.append(el("p", "state no", got.problem)); }
    }
    box.append(el("h3", null, "Join my other computer"), card);
  }

  function setUp(box) {
    if (got.joining) { return joining(box); }
    const about = el("div", "card");
    about.append(el("p", null, "With your own cloud, Mikuda answers on your phone also when this computer is off. It lives in your own free Cloudflare account, and only you have the key."));
    const list = el("ul", "learned");
    for (const line of ["What goes there: your chats, tasks, helpers, results, and what waits for your yes.",
      "Never: passwords, the people book, or anything from private mode.",
      "Your screen and your files only if you switch that on later, and locked: the cloud cannot read them.",
      "The cloud must be able to read what its helpers work on.",
      "The free plan is enough for one person. The AI costs what its maker asks."]) { list.append(el("li", null, line)); }
    about.append(list);
    box.append(about);
    const card = el("div", "card");
    if (got.doing) {
      card.append(el("p", null, "Setting up your cloud. This takes one or two minutes."), stateMark("ok", "Working"));
      box.append(card);
      return;
    }
    const steps = el("ol", "learned");
    for (const step of ["Make a free account at cloudflare.com, if you have none.",
      "Click the button. Cloudflare opens with the right boxes filled in. Press Continue, then Create Token.",
      "Copy the key it shows, and paste it here."]) { steps.append(el("li", null, step)); }
    const key = input("Paste the key", "password");
    const row = el("div", "keyrow");
    const pick = el("select");
    pick.setAttribute("aria-label", "AI in the cloud");
    for (const ai of got.ais.filter((one) => one.key)) {
      const option = el("option", null, ai.title);
      option.value = ai.id;
      pick.append(option);
    }
    const go = (again) => { const token = key.value; key.value = ""; act("cloud-begin", { token, ai: pick.value || "", again }); };
    row.append(key, smallButton("Set it up", () => go(false), "main"));
    card.append(steps, smallButton("Open Cloudflare", () => act("cloud-help")), row);
    if (pick.options.length) {
      const line = el("label", "row");
      line.append(el("span", "quiet small", "AI in the cloud"), pick);
      card.append(line, quiet("The key of this AI goes to your cloud too, and is kept there as a secret."));
    } else {
      card.append(quiet("No AI key is saved here yet. You can add one later: DeepSeek, ChatGPT, Gemini, Claude or OpenRouter, in Settings, Brain."));
    }
    if (got.there) {
      card.append(el("p", "state no", got.problem), quiet("Is it from another computer that you still use? Then do not take it over: join it, below."), quiet("Paste the key again and use it: what it keeps stays, and this computer gets a new key for it."), smallButton("Use the one that is there", () => go(true)));
    } else if (got.problem) { card.append(el("p", "state no", got.problem)); }
    box.append(el("h3", null, "Set it up"), card);
    joining(box);
  }

  const kinds = { mac: "💻", windows: "🖥️", linux: "🖥️", computer: "🖥️" };
  function device(one, computers) {
    const row = el("div", "switch"), words = el("span", "grow"), phone = !one.kind || one.kind === "phone";
    if (naming === one.id) {
      const name = input("Name", "text");
      name.value = one.name;
      name.maxLength = 40;
      const done = async () => { if (await change("cloud-rename", JSON.stringify({ id: one.id, name: name.value })) != null) { naming = null; await load(); } };
      name.addEventListener("keydown", (event) => { if (event.key === "Enter") { done(); } });
      row.className = "keyrow";
      row.append(name, smallButton("Save", done, "main"), smallButton("Cancel", () => { naming = null; draw(); }));
      return row;
    }
    words.append(el("span", null, phone ? "📱 " : (kinds[one.kind] || "🖥️") + " "), el("b", "mine", one.name));
    if (one.me) { words.append(" ", el("span", "quiet small", "This computer")); }
    words.append(el("br"), one.works ? stateMark("ok", "Works for you now") : one.on ? stateMark("ok", "On") : el("span", "quiet small", "Last seen " + new Date(one.seen).toLocaleString()));
    if (!phone && computers > 1 && one.place === 1) { words.append(" ", el("span", "quiet small", "Does jobs first")); }
    row.append(words);
    if (!phone && computers > 1 && one.place !== 1) { row.append(smallButton("Put first", () => act("cloud-first", one.id))); }
    if (one.kind) { row.append(smallButton("Rename", () => { naming = one.id; draw(); })); }
    // This one leaves by its own button, below.
    if (!one.me) { row.append(sureButton("Remove", async () => { if (await act("cloud-unlink", one.id) != null && one.setter) { lost = true; draw(); } })); }
    return row;
  }

  function asked(card) {
    const one = got.asks;
    line = null;
    const words = el("p");
    words.append(el("b", "mine", one.name), " ", el("span", null, "wants to come in. Does it show the same number?"));
    card.append(words, el("p", "bridgecode", six(one.number)));
    const row = el("div", "keyrow");
    const say = (yes) => act("cloud-let-in", { id: one.id, yes });
    row.append(smallButton("Let it in", () => say(true), "main"), smallButton("No", () => say(false)));
    card.append(row);
  }

  let lost = false;
  function devices(box) {
    const card = el("div", "card");
    const all = got.devices || [];
    const computers = all.filter((one) => one.kind && one.kind !== "phone").length;
    if (!all.length) { card.append(quiet("No phone is linked yet.")); }
    for (const one of all) { card.append(device(one, computers)); }
    if (all.length > 1) { card.append(quiet("A removed device is out at once. What it has already stays on it.")); }
    if (lost) { card.append(el("p", "state no", "That computer also had your Cloudflare key. If it is lost, delete the key \"Mikuda\" on Cloudflare's page too."), smallButton("Open Cloudflare", () => act("cloud-keys"))); }
    if (got.asks) { asked(card); }
    if (line) {
      card.append(el("p", null, "On the other computer open Mikuda, Settings, Phone and cloud, and type this under \"Join my other computer\". It works once, for 10 minutes."),
        el("p", "bridgecode", line.line), smallButton("Close", () => { line = null; load(); }));
    }
    if (code) {
      const drawn = (name, all) => {
        const one = document.createElementNS("http://www.w3.org/2000/svg", name);
        for (const [key, value] of Object.entries(all)) { one.setAttribute(key, value); }
        return one;
      };
      const picture = drawn("svg", { class: "linkcode", viewBox: "0 0 " + code.wide + " " + code.wide, role: "img", "aria-label": "Code for your phone", "shape-rendering": "crispEdges" });
      picture.append(drawn("path", { d: "M0 0h" + code.wide + "v" + code.wide + "H0z" }), drawn("path", { d: code.path }));
      const link = input("Link for your phone", "text");
      link.readOnly = true;
      link.value = code.link;
      link.addEventListener("focus", () => link.select());
      card.append(el("p", null, "Open Mikuda on your phone, press Link, and point it at this picture. It works once, for 10 minutes."), picture,
        quiet("No camera? Send yourself this line and paste it in the app:"), link, smallButton("Close", () => { code = null; load(); }));
    } else {
      const row = el("div", "keyrow");
      row.append(smallButton("Link a phone", async () => {
        const said = await change("cloud-link");
        if (said) { code = JSON.parse(said); line = null; await load(); }
      }, "main"));
      if (!line && !got.old) {
        row.append(smallButton("Add a computer", async () => {
          const said = await change("cloud-computer");
          if (said) { line = JSON.parse(said); await load(); }
        }));
      }
      card.append(row);
    }
    box.append(el("h3", null, "My devices"), card);
  }

  function running(box) {
    const now = got.now || {};
    const card = el("div", "card");
    const head = el("div", "switch");
    const words = el("span", "grow");
    words.append(el("b", null, "Your cloud"), el("br"), el("span", "quiet small", "Works when this computer is off."));
    head.append(words, got.problem || !now.version ? stateMark("no", got.problem ? "Not reached" : "Looking") : stateMark("ok", "On"));
    card.append(head);
    if (got.problem) { card.append(el("p", "state no", got.problem)); }
    if (got.private) { card.append(el("p", "state no", "Private mode is on: nothing goes to your cloud.")); }
    if (got.old) { card.append(quiet("Your cloud has an older program. Several computers need the new one. What it keeps stays."));
      if (got.sets_up) { card.append(smallButton("Update my cloud", () => act("cloud-renew"), "main")); } else { card.append(quiet("Update it on the computer that set it up.")); } }
    if (now.limit != null && got.sets_up) {
      const row = el("div", "keyrow");
      const most = input("AI answers a day", "number");
      most.value = now.limit;
      most.min = 0;
      most.max = 2000;
      row.append(el("span", "grow", "AI answers a day"), el("span", "quiet small", now.asks + " / " + now.limit), most, smallButton("Save", () => act("cloud-limit", most.value)));
      card.append(row);
    }
    card.append(switchRow("Share my chats", "What we say here can be read on your phone too. Not in private mode.", got.chats, false, (on) => act("cloud-chats", on ? "on" : "off")),
      switchRow("Jobs from my other devices may begin by themselves", "Only when nobody uses this computer, and only on web pages in the background. What is risky waits for your click.", got.phone_jobs, false, (on) => act("cloud-phone-jobs", on ? "on" : "off")),
      switchRow("My phone may see this screen", "Only the phone you linked, after your face, finger or code there. Banks, password managers and your private list stay grey. The bar here says it all the time, and Stop ends it.", got.screen, false, (on) => act("cloud-screen", on ? "on" : "off")),
      ...(got.screen ? [switchRow("My phone may control this computer", "Your finger on the phone is then your mouse and keyboard here: it can open, write, send and delete, like your own hand. Not in banks and password managers, and not Mikuda's own buttons. Touch the mouse or a key here, and the phone loses it at once.", got.control, false, (on) => act("cloud-control", on ? "on" : "off"))] : []),
      switchRow("My other computers may see this screen", "Only the computers in your bridge, and each time the password or finger of that computer is asked first. Banks, password managers and your private list stay grey. The bar here says who looks, and Stop ends it.", got.pc_screen, false, (on) => act("cloud-pc-screen", on ? "on" : "off")),
      ...(got.pc_screen ? [switchRow("My other computers may control this computer", "Their mouse and keyboard then work here: they can open, write, send and delete, like your own hand. Not in banks and password managers, not where a password is typed, and not Mikuda's own buttons. Touch the mouse or a key here, and it is let go at once.", got.pc_control, false, (on) => act("cloud-pc-control", on ? "on" : "off"))] : []),
      smallButton("Stop everything, on all devices", () => act("cloud-stop"), "danger plain small"));
    box.append(card);
    devices(box);
    filesPage.draw(box, got, (fresh) => fresh ? load() : draw());
    if (!got.sets_up) { return member(box, now); }
    const ai = el("div", "card");
    for (const one of got.ais) {
      const row = el("div", "switch");
      row.append(el("span", "grow", one.title));
      if (one.there) { row.append(stateMark("ok", "In your cloud")); }
      else if (one.key) { row.append(smallButton("Put its key there", () => act("cloud-ai", one.id))); }
      else { row.append(el("span", "quiet small", "No key here")); }
      ai.append(row);
    }
    box.append(el("h3", null, "AI in the cloud"), ai);
    const end = el("div", "card");
    end.append(quiet("Deletes everything that is kept there, and unlinks all your devices. What is on this computer stays."),
      sureButton("Remove my cloud", () => { code = line = null; return act("cloud-remove"); }));
    box.append(el("h3", null, "Remove"), end);
  }

  /* One that joined: the Cloudflare key is not here. */
  function member(box, now) {
    if (now.version && now.setter === false) {
      const care = el("div", "card"), key = input("Paste the key", "password"), row = el("div", "keyrow"), ai = got.ais.find((one) => one.key);
      row.append(key, smallButton("Take care of it here", () => { const token = key.value; key.value = ""; act("cloud-begin", { token, ai: ai ? ai.id : "", again: true }); }, "main"));
      care.append(el("p", null, "The computer that set up your cloud is gone, so nobody can update it. Make a new key at Cloudflare and paste it here. What the cloud keeps stays."));
      if (got.doing) { care.append(stateMark("ok", "Working")); } else { care.append(smallButton("Open Cloudflare", () => act("cloud-help")), row); }
      if (ai) { care.append(quiet("The AI in the cloud is then:"), el("b", "mine", ai.title)); }
      box.append(el("h3", null, "Your cloud"), care);
    }
    const end = el("div", "card");
    end.append(quiet("This computer leaves. Your cloud and the other devices go on, and what is here stays."), sureButton("Leave", () => act("cloud-leave")));
    box.append(el("h3", null, "Leave the bridge"), end);
  }

  function draw() {
    const box = $("setcloud");
    // Not while the user writes in it.
    if (box.contains(document.activeElement) && ["INPUT", "SELECT"].includes(document.activeElement.tagName) && more && !got.asks && !got.joining) { return; }
    box.replaceChildren();
    (got.on ? running : setUp)(box);
  }
  async function load(quietly) {
    clearTimeout(poll);
    const fresh = await get("cloud");
    if (!fresh) { return; }
    got = fresh;
    more = !!quietly;
    draw();
    if ($("part-cloud").classList.contains("shown") && $("prefs").classList.contains("shown")) { poll = setTimeout(() => load(true), got.doing || got.joining || got.asks || filesPage.goes(got) ? 1500 : line ? 2500 : 10000); }
  }
  return { load };
})();
