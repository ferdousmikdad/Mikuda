/* The one list: Mikuda, helpers and the user's devices, and the device at the
   side of the chat. */
const listPage = (() => {
  const PC = '<svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="12" rx="2"/><path d="M9 20h6M12 16v4"/></svg>';
  const LAPTOP = '<svg viewBox="0 0 24 24"><rect x="5" y="5" width="14" height="10" rx="1.5"/><path d="M2 19h20"/></svg>';
  const PHONE = '<svg viewBox="0 0 24 24"><rect x="7" y="2.5" width="10" height="19" rx="2.5"/><path d="M11 18.5h2"/></svg>';
  const JOB = '<svg viewBox="0 0 24 24"><path d="M4 8h16v10.5a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z"/><path d="M9 8V6.5a2 2 0 0 1 2-2h2a2 2 0 0 1 2 2V8"/></svg>';
  /* The colours of the design team's faces: its head first, then its experts. */
  const TEAM = [7, 1, 0, 4, 8, 3];
  const colourOf = (face) => "own t-" + (face % 12 + 5 * Math.floor(face / 12)) % 12;
  /* Which helpers work now, and who ended a moment ago. */
  let busy = [];
  const done = new Set();
  const unread = new Set();
  let first = true, all = [], shares = [], others = {}, work = null, experts = false, side = null, past = [], today = null, poll = null, drawn = "";

  /* The colour of who speaks. */
  function tint(name) {
    if (!name || name === "Mikuda" || name === "mikuda") { return "t-blue"; }
    const helper = team.helpers.concat(team.branches).find((one) => one.name === name || one.chat === name);
    if (helper) { return colourOf(helper.face); }
    const expert = team.experts.find((one) => one.name === name);
    return name.startsWith("group:") ? "t-blue" : "own t-" + TEAM[expert ? 1 + Math.min(expert.kind, 4) : 0];
  }
  /* A helper's own face, and in it what it does. */
  function ownFace(one) { return "own-" + one.face + "-" + (busy.includes(one.id) ? "working" : (one.waits || []).length ? "asking" : done.has(one.id) ? "done" : "idle"); }
  function works(ids) {
    if (String(ids) === String(busy)) { return; }
    for (const id of busy.filter((one) => !ids.includes(one))) {
      done.add(id);
      setTimeout(() => { done.delete(id); draw(); headFace(); }, 5000);
    }
    if (ids.length < busy.length) { loadAgents(); }
    busy = ids;
    draw();
    headFace();
  }
  /* The user chooses a face nobody else has: a shape and a colour. */
  function chooser(who, changed) {
    const box = el("div"), shapes = el("div", "faces12"), colours = el("div", "faces12");
    const taken = team.helpers.concat(team.branches).filter((one) => one.id !== who.id).map((one) => one.face);
    let now = who.face;
    const made = (shape, colour) => shape + 12 * ((5 * (colour - shape + 12)) % 12), colour = () => (now % 12 + 5 * Math.floor(now / 12)) % 12;
    const button = (face, label, inside) => {
      const one = el("button");
      one.type = "button";
      one.title = label;
      one.setAttribute("aria-label", label);
      one.setAttribute("aria-pressed", face === now ? "true" : "false");
      one.disabled = taken.includes(face);
      one.append(inside);
      one.addEventListener("click", () => { now = face; changed(now); fill(); });
      return one;
    };
    const SHAPES = ["Cat", "Drop", "Star", "Sprout", "Fox", "Acorn", "Ghost", "Robot", "Cube", "Owl", "Frog", "Egg"];
    const COLOURS = ["Violet", "Blue", "Yellow", "Green", "Orange", "Brown", "Pink", "Red", "Teal", "Indigo", "Lime", "Silver"];
    function fill() {
      shapes.replaceChildren(...SHAPES.map((name, at) => { const img = el("img"), face = made(at, colour()); img.alt = ""; img.src = base + "face/own-" + face + "-idle"; return button(face, name, img); }));
      colours.replaceChildren(...COLOURS.map((name, at) => button(made(now % 12, at), name, el("i", "t-" + at))));
    }
    fill();
    box.append(shapes, colours);
    return box;
  }
  /* Mikuda's own words, and [what the user wrote or a number], which stay as they are. */
  function into(node, parts) {
    for (const part of [].concat(parts)) {
      if (node.childNodes.length) { node.append(" "); }
      node.append(Array.isArray(part) ? el("span", "mine", part[0]) : el("span", null, part));
    }
    return node;
  }
  const plain = (parts) => [].concat(parts).flat().join(" ");
  const isPhone = (one) => !one.kind || one.kind === "phone";
  function sign(one) {
    const made = el("span", "face");
    made.innerHTML = isPhone(one) ? PHONE : one.kind === "mac" ? LAPTOP : PC;
    made.append(el("i", one.on ? "on" : null));
    return made;
  }
  function row(one) {
    const made = el("button", "chat-item" + (one.expert ? " expert" : "")), words = el("span", "words"), who = el("span", "who"), at = el("span", "at mine", one.at || "");
    made.type = "button";
    let face = one.sign;
    if (!face) {
      face = el("span", "face " + one.tint);
      const picture = el("img");
      picture.alt = "";
      picture.src = base + "face/" + one.face;
      face.append(picture);
    }
    who.append(into(el("b"), one.own ? [[one.name]] : one.name));
    if (one.crown) { who.insertAdjacentHTML("beforeend", CROWN); }
    if (one.tag) { who.append(into(el("span", "tag"), one.tag)); }
    if (one.fold) { who.append(one.fold); }
    words.append(who, into(el("span", "last"), one.said ? [[one.last]] : one.last));
    if (one.fresh) { const dot = el("i", "new"); dot.title = "New"; at.append(dot); }
    made.append(face, words, at);
    made.setAttribute("aria-current", one.now ? "true" : "false");
    made.addEventListener("click", one.open);
    return made;
  }
  function chat(which, name, face, or, more) {
    const said = lastSaid[which];
    return { name, face, tint: tint(which), last: said ? said.text : or, said: !!said, at: said ? said.at : "", time: said ? said.time : 0, fresh: unread.has(which),
      now: talking() && chatShown === which, open: () => showChat(which), ...more };
  }
  function seen(one) { return one.seen ? ["Last seen", [when(Math.round(one.seen / 1000))]] : "Off"; }
  function device(one) {
    const files = shares.find((other) => other.id === one.id);
    return { name: one.name, own: !!one.kind || !one.me, sign: sign(one), last: one.me ? "This computer" : !one.on ? seen(one) : files && files.files ? "On · its files can be opened" : "On",
      time: 0, later: one.on ? 1 : 3, now: side === one.id, open: () => show(side === one.id && $("app").classList.contains("beside") ? null : one.id) };
  }
  function rows() {
    const first = [chat("mikuda", "Mikuda", agentNow ? "idle" : mood || "idle", "Ask me anything.")], rest = [];
    if (work) { first.push({ name: "Job", tag: work.tag, sign: jobSign(), last: work.now, said: true, at: work.time, open: () => { jobHidden = ""; showChat("mikuda"); home(false); } }); }
    if (team.experts.length) {
      const fold = el("span", "team");
      fold.setAttribute("role", "button");
      fold.setAttribute("aria-label", experts ? "Hide the experts" : "Show the experts");
      fold.setAttribute("aria-expanded", experts ? "true" : "false");
      fold.innerHTML = CHEVRON;
      fold.addEventListener("click", (event) => { event.stopPropagation(); experts = !experts; draw(); });
      rest.push(chat("design", team.lead, "designer-" + (agentNow ? mood : "idle"), "Show me a design you like.", { crown: true, fold, under: experts ? team.experts.map((one) => {
        const app = one.app ? one.app.charAt(0).toUpperCase() + one.app.slice(1) : one.skill;
        return { name: one.name, tag: [[app]], face: "expert-" + one.kind + "-" + (agentNow === one.name ? mood : "idle"), tint: tint(one.name), last: agentNow === one.name ? "Working…" : ["Works in", [app]], expert: true, open: () => showChat("design") };
      }) : [], ...(agentNow ? { last: ["Working with", [agentNow]], said: false } : {}) }));
    }
    for (const group of [...new Set(team.helpers.filter((one) => one.group && !one.branch).map((one) => one.group))].sort()) {
      rest.push(chat("group:" + group, ["All in", [group]], "idle", "They work side by side."));
    }
    for (const one of team.helpers) {
      const branch = team.branches.find((other) => other.id === one.branch);
      rest.push(chat(one.chat, one.name, ownFace(one), [[one.job]], { own: true, tag: one.waits.length ? [[one.waits.length], "waiting"] : branch ? [[branch.name]] : "", later: one.waits.length ? 0 : 1 }));
      if (one.waits.length) { rest[rest.length - 1].fresh = true; }
    }
    for (const one of team.branches) { rest.push(chat(one.chat, one.name, ownFace(one), [[one.asks + " / " + one.limit], "AI answers this week"], { own: true, crown: true, tag: "Manager" })); }
    rest.push(...all.map(device));
    // What was said last is on top; then who waits for the user, and what is on.
    rest.sort((a, b) => b.time - a.time || (a.later ?? 2) - (b.later ?? 2));
    return first.concat(rest).flatMap((one) => [one, ...(one.under || [])]);
  }
  function jobSign() { const made = el("span", "face"); made.innerHTML = JOB; return made; }
  function draw() {
    if (quick) { return; }
    const words = $("listfind").value.trim(), has = (one) => (plain(one.name) + " " + plain(one.last) + " " + plain(one.tag || "")).toLowerCase().includes(words.toLowerCase());
    const shown = rows().filter((one) => !words || has(one));
    // Not drawn again when it is the same: a row stays under the pointer.
    const now = JSON.stringify([words, shown.map((one) => [one.name, one.last, one.tag, one.at, one.fresh, one.now, one.face, one.sign && one.sign.innerHTML]), experts]);
    if (now === drawn) { return; }
    drawn = now;
    const focus = [...$("rows").children].indexOf(document.activeElement);
    $("rows").replaceChildren(...shown.map(row));
    if (words) {
      const more = el("button", "plain small", "Search everything");
      more.type = "button";
      more.addEventListener("click", () => { openPalette(); $("paletteinput").value = words; fill(); });
      $("rows").append(more);
    }
    if (focus >= 0 && $("rows").children[focus]) { $("rows").children[focus].focus(); }
  }

  /* The device at the side. */
  const place = () => $("app").classList.toggle("beside", !!side && talking());
  function show(id) {
    side = id;
    if (id && !talking()) { go("chats"); }
    place();
    draw();
    drawSide();
    if (id) { more(); }
  }
  async function more() {
    const one = all.find((one) => one.id === side);
    if (!one) { return; }
    if (one.me) { const got = await get("day"); today = got ? got.jobs.filter((job) => job.on).map((job) => [job.what, job.when]).concat(got.duties.map((duty) => [duty.what, duty.when])) : []; }
    try {
      const answer = await fetch(base + "cloud-files-history", { method: "POST", body: "", cache: "no-store" });
      past = answer.ok ? await answer.json() : [];
    } catch (_) { past = []; }
    drawSide();
  }
  function section(title, lines, none) {
    const box = el("div", "sidebox");
    box.append(el("h3", null, title));
    for (const [name, sub] of lines) { const line = el("div", "line"); line.append(el("span", "mine", name), el("small", null, sub)); box.append(line); }
    if (!lines.length) { box.append(el("p", "quiet small", none)); }
    return box;
  }
  function drawSide() {
    const box = $("side"), one = all.find((one) => one.id === side);
    if (!one) { place(); box.replaceChildren(); return; }
    const head = el("div", "sidehead"), words = el("span", "grow"), shut = el("button", "round"), buttons = el("div", "sidebuttons"), act = el("div", "sidebox");
    words.append(el("b", one.kind || !one.me ? "mine" : null, one.name), into(el("small"), one.me ? "This computer" : one.on ? "On" : seen(one)));
    shut.type = "button";
    shut.title = "Close";
    shut.setAttribute("aria-label", "Close");
    shut.append(icon("M6.5 6.5l11 11M17.5 6.5l-11 11"));
    shut.addEventListener("click", () => show(null));
    head.append(sign(one), words, shut);
    box.replaceChildren(head);
    const other = shares.find((each) => each.id === one.id), press = (name, run, look) => { const made = el("button", look || null, name); made.type = "button"; made.addEventListener("click", run); return made; };
    if (!isPhone(one) || one.me) { box.append(el("div", "screenpic" + (one.on ? "" : " off"))); }
    if (one.me) { buttons.append(press("See it", () => go("screen"), "main")); }
    if (other && others.asks) {
      const see = press("See it", () => visitPage.open(one.id, one.name, false), "main"), steer = press("Control", () => visitPage.open(one.id, one.name, true));
      see.disabled = !one.on || !other.seen;
      steer.disabled = !one.on || !other.steered;
      see.title = !one.on ? "It is off." : other.seen ? "" : "Switch it on there: Settings, Phone and cloud.";
      steer.title = !one.on ? "It is off." : other.steered ? "" : "Switch it on there: Settings, Phone and cloud.";
      buttons.append(see, steer);
    }
    if (other) {
      const files = press("Files", async () => { openSettings("cloud"); await cloudPage.load(); filesPage.open(one.id); }), job = press("Give it a job", () => { showChat("mikuda"); write("On my " + one.name + ", "); });
      files.disabled = !one.on || !other.files;
      files.title = !one.on ? "It is off." : other.files ? "" : "It shares nothing yet. Switch it on there: Settings, Phone and cloud.";
      job.disabled = !one.on;
      buttons.append(files, job);
    }
    buttons.append(press(all.length > 1 || one.kind ? "Settings" : "Add a phone or a computer", () => openSettings("cloud")));
    act.append(buttons);
    if (other && one.on && !other.files) { act.append(el("p", "quiet small", "It shares nothing yet. Switch it on there: Settings, Phone and cloud.")); }
    box.append(act);
    if (one.me) { box.append(section("Daily jobs here", today || [], "No daily jobs yet.")); }
    const lines = past.filter((each) => one.me || each.with === one.name).slice(0, 5).map((each) => [each.name, when(each.at)]);
    box.append(section("Last files", lines, "No file went anywhere yet."));
  }
  async function load() {
    clearTimeout(poll);
    if (quick || closed) { return; }
    if (!document.hidden) {
      const got = await get("cloud"), mac = /mac/i.test(navigator.platform);
      if (got) {
        all = got.on && got.devices && got.devices.length ? got.devices : [{ id: "me", me: true, on: true, name: "This computer", kind: "" , mac }];
        if (!got.on) { all[0].kind = mac ? "mac" : "windows"; }
        shares = got.on ? got.files.computers : [];
        others = { asks: got.asks_you };
        // The other computer is at the side from the start, where there is room.
        const other = first && innerWidth > 1020 && all.find((one) => shares.some((each) => each.id === one.id && each.on));
        first = false;
        if (other) { side = other.id; place(); }
        if (side && !all.some((one) => one.id === side)) { side = null; }
        draw();
        drawSide();
      }
    }
    poll = setTimeout(load, 30000);
  }

  return { ownFace, works, chooser,
    draw, load, tint, place, device: show,
    /* Something new in a chat that is not looked at. */
    came: (which) => { if (!talking() || chatShown !== which) { unread.add(which); } },
    read: (which) => unread.delete(which),
    job: (now) => { work = now; draw(); },
  };
})();
/* The two menus of the list. */
function menu(name, button, open) {
  $(name).hidden = !open;
  $(button).setAttribute("aria-expanded", open ? "true" : "false");
}
for (const [name, button] of [["places", "more"], ["addmenu", "addnew"]]) {
  $(button).addEventListener("click", () => menu(name, button, $(name).hidden));
  $(name).addEventListener("click", () => menu(name, button, false));
  document.addEventListener("click", (event) => { if (!$(name).hidden && !event.composedPath().some((one) => one.id === name || one.id === button)) { menu(name, button, false); } });
}
$("listfind").addEventListener("input", () => listPage.draw());
$("listfind").addEventListener("keydown", (event) => {
  if (event.key === "Enter" && $("rows").firstElementChild) { $("rows").firstElementChild.click(); $("listfind").value = ""; listPage.draw(); }
});
$("newdevice").addEventListener("click", () => openSettings("cloud"));
$("back").addEventListener("click", () => { if (talking()) { $("app").classList.add("listed"); } else { closeTask(); go("chats"); } });
window.addEventListener("focus", () => listPage.load());
