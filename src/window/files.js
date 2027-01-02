/* Files between the user's own devices: what this computer shares, and what
   the others have. */
const filesPage = (() => {
  let at = null, shown = null, word = "", busy = false, problem = "", doing = null, naming = null, moving = null, found = null, past = null, redraw = () => {};
  const quiet = (text) => el("p", "quiet small", text);
  const size = (bytes) => bytes < 1000 ? bytes + " B" : bytes < 1e6 ? Math.round(bytes / 1000) + " KB" : bytes < 1e9 ? (bytes / 1e6).toFixed(1) + " MB" : (bytes / 1e9).toFixed(2) + " GB";
  const say = (what, body) => change(what, typeof body === "string" ? body : JSON.stringify(body));
  function input(label, value) {
    const one = el("input");
    one.type = "text";
    one.placeholder = label;
    one.value = value || "";
    one.autocomplete = "off";
    one.spellcheck = false;
    one.setAttribute("aria-label", label);
    return one;
  }
  function onEnter(box, then) { box.addEventListener("keydown", (event) => { if (event.key === "Enter") { then(); } }); return box; }

  /* One question to the other computer. */
  async function ask(more) {
    busy = true; problem = ""; redraw();
    let said = null;
    try {
      const answer = await fetch(base + "cloud-files", { method: "POST", body: JSON.stringify({ to: at, ...more }), cache: "no-store" });
      const text = await answer.text();
      if (answer.ok) { said = JSON.parse(text); } else { problem = text; }
    } catch (_) { problem = "Mikuda does not answer."; }
    busy = false;
    return said;
  }
  async function open(id) {
    at = id; shown = null; word = ""; doing = naming = moving = null;
    const said = await ask({ op: "hello" });
    if (said) { shown = { roots: said.roots, full: said.full, all: said.roots.map((one) => ({ ...one, folder: true })), top: true, near: said.near }; }
    redraw();
  }
  async function go(path) {
    const before = shown, said = await ask({ op: "list", path });
    doing = naming = null;
    if (said) { shown = { ...before, ...said, top: false, search: false }; word = ""; }
    redraw();
  }
  async function search(text) {
    word = text;
    const before = shown, said = await ask({ op: "find", what: text });
    doing = naming = null;
    if (said) { shown = { ...before, ...said, top: false, search: true, more: false }; }
    redraw();
  }
  async function alter(more) {
    const said = await ask(more);
    doing = naming = moving = null;
    if (said && shown.path && !shown.search) { await go(shown.path); } else if (said && shown.search) { await search(word); } else { redraw(); }
  }

  function share(box, got) {
    const files = got.files, card = el("div", "card"), row = el("div", "keyrow");
    card.append(el("p", null, "What may my other devices reach on this computer?"));
    for (const [id, label] of [["", "Nothing"], ["folders", "Chosen folders"], ["all", "The whole computer"]]) {
      const one = smallButton(label, async () => { if (await say("cloud-share", id || "off") != null) { redraw(true); } }, files.share === id ? "main" : null);
      one.setAttribute("aria-pressed", files.share === id ? "true" : "false");
      row.append(one);
    }
    card.append(row);
    if (files.share === "folders") {
      const list = files.folders || [];
      if (!list.length) { card.append(quiet("No folder is chosen yet.")); }
      for (const path of list) {
        const line = el("div", "switch");
        line.append(el("span", "grow mine", path), smallButton("Remove", async () => { if (await say("cloud-share-folder", { path, on: false }) != null) { redraw(true); } }));
        card.append(line);
      }
      const add = async (path) => { if (await say("cloud-share-folder", { path, on: true }) != null) { redraw(true); } };
      const more = el("div", "keyrow"), path = input("The whole path of a folder");
      for (const one of files.places.filter((place) => !list.includes(place.path))) { more.append(smallButton(one.name, () => add(one.path))); }
      onEnter(path, () => add(path.value));
      more.append(path, smallButton("Add", () => add(path.value)));
      card.append(more);
    }
    if (files.share) {
      card.append(switchRow("Full control of files", "My other devices may also move, rename and delete what is shared, and open files and apps here. Deleted files go to the Recycle Bin or Trash.", files.full, false, async (on) => { if (await say("cloud-share-full", on ? "on" : "off") != null) { redraw(true); } }),
        quiet("Never, also with the whole computer: saved passwords, logins of browsers, Mikuda's keys and the system's own files. The bar says it when files are read, and Stop ends it."));
    }
    box.append(el("h3", null, "Files for my other devices"), card);
  }

  function row(one) {
    const line = el("div", "switch"), words = el("span", "grow");
    if (naming === one.path) {
      const name = input("Name", one.name), done = () => alter({ op: "rename", path: one.path, name: name.value });
      line.className = "keyrow";
      line.append(onEnter(name, done), smallButton("Save", done, "main"), smallButton("Cancel", () => { naming = null; redraw(); }));
      return line;
    }
    words.append(el("span", null, one.folder ? "📁 " : "📄 "));
    if (one.folder) { const into = smallButton(one.name, () => go(one.path), "plain mine"); words.append(into); } else { words.append(el("span", "mine", one.name)); }
    if (!one.folder) { words.append(el("br"), el("span", "quiet small", size(one.size) + " · " + new Date(one.time * 1000).toLocaleDateString())); }
    line.append(words);
    if (!one.folder) { line.append(smallButton("Bring", async () => { if (await say("cloud-files-bring", { to: at, path: one.path }) != null) { redraw(true); } }, "main")); }
    if (shown.full && !shown.top) { line.append(smallButton(doing === one.path ? "Less" : "More", () => { doing = doing === one.path ? null : one.path; redraw(); })); }
    if (doing !== one.path || !shown.full) { return line; }
    const all = el("div"), more = el("div", "keyrow");
    if (!one.folder) { more.append(smallButton("Open it there", () => alter({ op: "open", path: one.path }))); }
    more.append(smallButton("Rename", () => { naming = one.path; redraw(); }), smallButton("Move", () => { moving = one; doing = null; redraw(); }), sureButton("Delete", () => alter({ op: "bin", path: one.path })));
    all.append(line, more);
    return all;
  }

  function others(box, got) {
    const all = got.files.computers, card = el("div", "card");
    if (!all.length) { return; }
    const title = el("h3", null, "Files on my other computers");
    title.dataset.files = "yes";
    box.append(title, card);
    const pick = el("div", "keyrow");
    for (const one of all) {
      const button = smallButton(one.name, () => open(one.id), at === one.id ? "main mine" : "mine");
      button.disabled = busy || !one.on || !one.files;
      pick.append(button);
      if (!one.on) { pick.append(el("span", "quiet small", "Off")); } else if (!one.files) { pick.append(el("span", "quiet small", "Shares nothing")); }
    }
    card.append(pick);
    if (!all.some((one) => one.files)) { card.append(quiet("On the other computer: Settings, Phone and cloud, \"Files for my other devices\".")); }
    if (busy) { card.append(quiet("Asking the other computer. This can take some seconds.")); }
    if (problem) { card.append(el("p", "state no", problem)); }
    if (shown && !busy) {
      const top = el("div", "keyrow"), text = input("A part of the name", word), find = () => { if (text.value.trim()) { search(text.value.trim()); } };
      top.append(onEnter(text, find), smallButton("Find", find));
      if (!shown.top) { top.append(smallButton("Start", () => { shown = { ...shown, all: shown.roots.map((one) => ({ ...one, folder: true })), top: true, search: false, path: null, up: null }; redraw(); })); }
      if (shown.up && !shown.search) { top.append(smallButton("Up", () => go(shown.up))); }
      card.append(top);
      if (shown.path && !shown.search) { card.append(el("p", "quiet small mine", shown.path)); }
      if (moving) {
        const line = el("div", "keyrow");
        line.append(el("span", null, "Move"), el("b", "mine", moving.name));
        if (shown.path && !shown.search) { line.append(smallButton("Put it here", () => alter({ op: "move", path: moving.path, to: shown.path }), "main")); } else { line.append(el("span", "quiet small", "Open the folder it shall go to.")); }
        line.append(smallButton("Cancel", () => { moving = null; redraw(); }));
        card.append(line);
      }
      if (!shown.all.length) { card.append(quiet(shown.search ? "No file with that name is shared there." : "Nothing is here.")); }
      for (const one of shown.all) { card.append(row(one)); }
      if (shown.more) { card.append(quiet("There is more. Find it by its name.")); }
      if (shown.full && shown.top) {
        const app = input("Name of an app there"), start = () => { if (app.value.trim()) { alter({ op: "app", name: app.value.trim() }); } }, line = el("div", "keyrow");
        line.append(onEnter(app, start), smallButton("Open it there", start));
        card.append(line);
      }
    }
    if (at && shown) { sends(card); }
  }

  /* From here to there. */
  function sends(card) {
    const line = el("div", "keyrow"), text = input("A file here: a part of its name, or its path");
    const give = async (path) => { if (await say("cloud-files-send", { to: at, path }) != null) { found = null; redraw(true); } };
    const go = async () => {
      const what = text.value.trim();
      if (!what) { return; }
      if (/[\\/]/.test(what)) { return give(what); }
      const said = await say("cloud-files-own", what);
      if (said != null) { found = JSON.parse(said); text.blur(); redraw(); }
    };
    line.append(onEnter(text, go), smallButton("Send a file there", go));
    card.append(line);
    if (found && !found.length) { card.append(quiet("No file with that name is here.")); }
    for (const one of found || []) {
      const row = el("div", "switch"), words = el("span", "grow mine", one.name);
      words.append(el("br"), el("span", "quiet small mine", one.path));
      row.append(words, smallButton("Send", () => give(one.path), "main"));
      card.append(row);
    }
  }

  const states = { done: "Done", stopped: "Stopped", failed: "Did not work" };
  function going(box, got) {
    const all = got.files.going, card = el("div", "card");
    for (const one of all) {
      const line = el("div", "switch"), words = el("span", "grow");
      words.append(el("span", null, one.comes ? "⬇️ " : "⬆️ "), el("b", "mine", one.name), el("br"), el("span", "quiet small mine", one.with + (one.size ? " · " + size(one.done) + " / " + size(one.size) : "")));
      if (one.near) { words.append(" ", el("span", "quiet small", "Straight, in the same network")); }
      if (one.why && one.state === "failed") { words.append(el("br"), el("span", "state no", one.why)); }
      line.append(words);
      if (one.state === "goes") {
        const bar = el("progress");
        bar.max = one.size || 1;
        bar.value = one.done;
        bar.setAttribute("aria-label", "How far it is");
        line.append(bar, smallButton("Stop", async () => { if (await say("cloud-files-stop", String(one.id)) != null) { redraw(true); } }, "danger plain small"));
      } else { line.append(stateMark(one.state === "failed" ? "no" : "ok", states[one.state])); }
      card.append(line);
    }
    const ways = { gave: "Copied from here", got: "Came from another device", brought: "Brought here", sent: "Sent", moved: "Moved here by another device", renamed: "Renamed here by another device", binned: "Put into the bin by another device", opened: "Opened here by another device" };
    if (past) {
      if (!past.length) { card.append(quiet("No file went anywhere yet.")); }
      for (const one of past) {
        const line = el("div", "switch"), words = el("span", "grow");
        words.append(el("span", null, ways[one.what] || one.what), ": ", el("b", "mine", one.name), el("br"), el("span", "quiet small mine", one.with + " · " + new Date(one.at * 1000).toLocaleString()));
        line.append(words);
        card.append(line);
      }
    }
    card.append(smallButton(past ? "Close" : "What went where", async () => {
      if (past) { past = null; } else { const said = await say("cloud-files-history", ""); past = said == null ? null : JSON.parse(said); }
      redraw();
    }));
    box.append(el("h3", null, "Files on their way"), card);
  }

  return {
    /* From the device at the side of the chat. */
    async open(id) {
      const going = open(id);
      const title = [...document.querySelectorAll("#setcloud h3")].find((one) => one.dataset.files);
      if (title) { title.scrollIntoView({ block: "start" }); }
      await going;
    },
    draw(box, got, again) {
      redraw = again;
      share(box, got);
      others(box, got);
      if (got.files.going.length || got.files.share || got.files.computers.some((one) => one.files)) { going(box, got); }
    },
    goes: (got) => got.files.going.some((one) => one.state === "goes"),
  };
})();
