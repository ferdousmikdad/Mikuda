/* The user's own cloud and phone. */
const cloudPage = (() => {
  let got = null, poll = null, code = null, more = false;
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

  function setUp(box) {
    const about = el("div", "card");
    about.append(el("p", null, "With your own cloud, Mikuda answers on your phone also when this computer is off. It lives in your own free Cloudflare account, and only you have the key."));
    const list = el("ul", "learned");
    for (const line of ["What goes there: your chats, tasks, helpers, results, and what waits for your yes.",
      "Never: passwords, your files, the people book, or anything from private mode.",
      "Your screen only if you switch that on later, and locked: the cloud cannot read it.",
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
      card.append(el("p", "state no", got.problem), quiet("Paste the key again and use it: what it keeps stays, and this computer gets a new key for it."), smallButton("Use the one that is there", () => go(true)));
    } else if (got.problem) { card.append(el("p", "state no", got.problem)); }
    box.append(el("h3", null, "Set it up"), card);
  }

  function devices(box) {
    const card = el("div", "card");
    const all = got.devices || [];
    if (!all.length) { card.append(quiet("No phone is linked yet.")); }
    for (const one of all) {
      const row = el("div", "switch");
      const words = el("span", "grow");
      words.append(el("b", "mine", one.name), el("br"), el("span", "quiet small", "Last seen " + new Date(one.seen).toLocaleString()));
      row.append(words, sureButton("Unlink", () => act("cloud-unlink", one.id)));
      card.append(row);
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
      card.append(smallButton("Link a phone", async () => {
        const said = await change("cloud-link");
        if (said) { code = JSON.parse(said); await load(); }
      }, "main"));
    }
    box.append(el("h3", null, "Phones"), card);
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
    if (got.old) { card.append(quiet("Your cloud has an older program. The live screen needs the new one. What it keeps stays."), smallButton("Update my cloud", () => act("cloud-renew"), "main")); }
    if (now.limit != null) {
      const row = el("div", "keyrow");
      const most = input("AI answers a day", "number");
      most.value = now.limit;
      most.min = 0;
      most.max = 2000;
      row.append(el("span", "grow", "AI answers a day"), el("span", "quiet small", now.asks + " / " + now.limit), most, smallButton("Save", () => act("cloud-limit", most.value)));
      card.append(row);
    }
    card.append(switchRow("Share my chats", "What we say here can be read on your phone too. Not in private mode.", got.chats, false, (on) => act("cloud-chats", on ? "on" : "off")),
      switchRow("Jobs from my phone may begin by themselves", "Only when nobody uses this computer, and only on web pages in the background. What is risky waits for your click.", got.phone_jobs, false, (on) => act("cloud-phone-jobs", on ? "on" : "off")),
      switchRow("My phone may see this screen", "Only the phone you linked, after your face, finger or code there. Banks, password managers and your private list stay grey. The bar here says it all the time, and Stop ends it.", got.screen, false, (on) => act("cloud-screen", on ? "on" : "off")),
      ...(got.screen ? [switchRow("My phone may control this computer", "Your finger on the phone is then your mouse and keyboard here: it can open, write, send and delete, like your own hand. Not in banks and password managers, and not Mikuda's own buttons. Touch the mouse or a key here, and the phone loses it at once.", got.control, false, (on) => act("cloud-control", on ? "on" : "off"))] : []),
      smallButton("Stop all work in the cloud", () => act("cloud-stop"), "danger plain small"));
    box.append(card);
    devices(box);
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
    end.append(quiet("Deletes everything that is kept there, and unlinks your phones. What is on this computer stays."),
      sureButton("Remove my cloud", () => { code = null; return act("cloud-remove"); }));
    box.append(el("h3", null, "Remove"), end);
  }

  function draw() {
    const box = $("setcloud");
    // Not while the user writes in it.
    if (box.contains(document.activeElement) && ["INPUT", "SELECT"].includes(document.activeElement.tagName) && more) { return; }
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
    if ($("part-cloud").classList.contains("shown") && $("prefs").classList.contains("shown")) { poll = setTimeout(() => load(true), got.doing ? 1500 : 10000); }
  }
  return { load };
})();
