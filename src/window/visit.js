/* Another computer of the user's, over the whole window. Pictures come from
   Mikuda's own local server, and the mouse and keys go back the same way. The
   other computer checks each of them. */
const visitPage = (() => {
  const MAC = /mac/i.test(navigator.platform), FAR = 4, EVERY = 40;
  let id = 0, name = "", state = {}, shown = 0, wish = false, out = [], sending = false, press = null, rolled = 0, hint = "", direct = false;
  const board = $("visitboard"), keys = $("visitkeys"), paint = board.getContext("2d");
  const controls = () => id && state.control === true;

  /* ---- What comes ---- */
  async function whole(body) {
    const picture = await createImageBitmap(new Blob([body], { type: "image/jpeg" }));
    if (board.width !== picture.width || board.height !== picture.height) { board.width = picture.width; board.height = picture.height; }
    paint.drawImage(picture, 0, 0);
    picture.close();
  }
  /* For each part its place and size, how long its file is, and the file. */
  async function parts(body) {
    const data = new DataView(body.buffer, body.byteOffset, body.byteLength), all = [];
    for (let at = 0; at + 12 <= body.length;) {
      const end = at + 12 + data.getUint32(at + 8);
      if (end > body.length) { throw new Error("broken"); }
      all.push([data.getUint16(at), data.getUint16(at + 2), createImageBitmap(new Blob([body.subarray(at + 12, end)], { type: "image/jpeg" }))]);
      at = end;
    }
    for (const [x, y, file] of all) { const picture = await file; paint.drawImage(picture, x, y); picture.close(); }
  }
  function word(said) {
    if ("straight" in said) { direct = said.straight; }
    else if (said.stopped) { hint = "Everything is stopped there."; }
    else if (said.no || said.lost) { hint = said.no || said.lost; if (said.lost) { state.control = false; } }
    else {
      const had = state.control;
      state = said;
      if (state.control && !had) { hint = ""; keys.focus(); }
      if (wish && state.may) { wish = false; say({ control: true }); }
    }
    draw();
  }
  async function follow(mine) {
    while (id === mine) {
      let got;
      try {
        const answer = await fetch(base + "visit?id=" + mine, { cache: "no-store" });
        if (!answer.ok) { return close("Mikuda does not answer."); }
        got = new Uint8Array(await answer.arrayBuffer());
      } catch (_) { return id === mine && close("Mikuda does not answer."); }
      if (id !== mine) { return; }
      const kind = String.fromCharCode(got[0]), number = Number(new DataView(got.buffer).getBigUint64(1)), body = got.subarray(9);
      if (kind === "O") { return close(new TextDecoder().decode(body) || "It is closed."); }
      try {
        if (kind === "J") { word(JSON.parse(new TextDecoder().decode(body))); }
        if (kind === "P" || kind === "R") {
          await (kind === "P" ? whole(body) : parts(body));
          if (id !== mine) { return; }
          const first = !shown;
          shown = number;
          if (first) { draw(); }
        }
      } catch (_) { return close("What came could not be shown."); }
    }
  }

  /* ---- What goes ---- */
  function say(one) {
    if (!id) { return; }
    const last = out[out.length - 1];
    // Only the newest place of the mouse counts.
    if (last && one.move && last.move) { last.move = one.move; }
    else if (last && one.text && last.text && last.on === one.on && last.text.length + one.text.length < 200) { last.text += one.text; }
    else if (last && one.scroll && last.scroll) { last.scroll += one.scroll; last.at = one.at; }
    else { out.push(one); }
    flush();
  }
  const act = (one) => { if (controls()) { say({ ...one, on: shown }); } };
  async function flush() {
    if (sending) { return; }
    sending = true;
    while (out.length && id) {
      const words = out.splice(0, 20);
      try {
        const answer = await fetch(base + "visit-say", { method: "POST", body: JSON.stringify({ id, words }), cache: "no-store" });
        if (!answer.ok) { hint = await answer.text(); draw(); }
      } catch (_) { /* The other question says it. */ }
      await new Promise((then) => setTimeout(then, EVERY));
    }
    sending = false;
  }
  function place(event) {
    const box = board.getBoundingClientRect(), part = (at, from, size) => Math.min(1, Math.max(0, (at - from) / size));
    return [part(event.clientX, box.left, box.width), part(event.clientY, box.top, box.height)];
  }
  board.addEventListener("pointerdown", (event) => {
    event.preventDefault();
    keys.focus();
    if (!controls() || press || event.button > 2 || event.button === 1) { return; }
    board.setPointerCapture(event.pointerId);
    press = { at: place(event), x: event.clientX, y: event.clientY, right: event.button === 2, drags: false };
  });
  board.addEventListener("pointermove", (event) => {
    if (!controls()) { return; }
    if (press && !press.right && !press.drags && Math.hypot(event.clientX - press.x, event.clientY - press.y) > FAR) { press.drags = true; act({ down: press.at }); }
    if (!press || press.drags) { act({ move: place(event) }); }
  });
  board.addEventListener("pointerup", (event) => {
    const was = press;
    press = null;
    if (!was) { return; }
    if (was.drags) { act({ up: place(event) }); } else { act({ tap: was.at, ...(was.right ? { button: "right" } : {}) }); }
  });
  board.addEventListener("pointercancel", (event) => { if (press && press.drags) { act({ up: place(event) }); } press = null; });
  board.addEventListener("contextmenu", (event) => event.preventDefault());
  // A held button is let go there when nothing is said for a while.
  setInterval(() => { if (press && press.drags) { const last = press.last || press.at; act({ move: last }); } }, 800);
  board.addEventListener("pointermove", (event) => { if (press) { press.last = place(event); } });
  board.addEventListener("wheel", (event) => {
    event.preventDefault();
    if (!controls()) { return; }
    rolled -= event.deltaMode ? event.deltaY * 40 : event.deltaY;
    const steps = Math.trunc(rolled / 40);
    if (steps) { rolled -= steps * 40; act({ scroll: Math.max(-20, Math.min(20, steps)), at: place(event) }); }
  }, { passive: false });

  const NAMES = { Enter: "enter", Tab: "tab", Escape: "esc", Backspace: "backspace", Delete: "delete", Insert: "insert", Home: "home", End: "end", PageUp: "pageup", PageDown: "pagedown", ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right" };
  function combination(event) {
    const main = MAC ? event.metaKey : event.ctrlKey, second = MAC ? event.ctrlKey : event.metaKey;
    // AltGr writes letters.
    if (event.getModifierState("AltGraph")) { return null; }
    const named = NAMES[event.key] || (/^F\d+$/.test(event.key) ? event.key : null);
    if (!named && !main && !second && !(event.altKey && !MAC)) { return null; }
    const code = /^(Key|Digit)(.)$/.exec(event.code || ""), key = named || (code ? code[2].toLowerCase() : event.key === " " ? "space" : event.key === "+" ? "plus" : event.key.length === 1 ? event.key : "");
    if (!key) { return ""; }
    const held = [main && (state.cmd || "ctrl"), second && (MAC ? "ctrl" : "win"), event.altKey && "alt", event.shiftKey && "shift"].filter(Boolean);
    return [...new Set(held), key].join("+");
  }
  keys.addEventListener("keydown", (event) => {
    event.stopPropagation();
    if (!controls()) { return; }
    if (event.isComposing) { return; }
    const made = combination(event);
    // Letters go through the box, so every keyboard and language works.
    if (made === null) { return; }
    event.preventDefault();
    if (made) { act({ press: made }); }
  });
  const typed = () => { const text = keys.value; keys.value = ""; for (const some of text.match(/[\s\S]{1,150}/gu) || []) { act({ text: some }); } };
  keys.addEventListener("input", (event) => { if (!event.isComposing) { typed(); } });
  keys.addEventListener("compositionend", typed);

  /* ---- The window ---- */
  let forget = null;
  function draw() {
    if (hint) { clearTimeout(forget); forget = setTimeout(() => { hint = ""; draw(); }, 7000); }
    const head = $("visithead");
    if (!id) { return; }
    const words = el("span", "grow"), button = (label, run, look) => { const made = el("button", look || null, label); made.type = "button"; made.addEventListener("click", () => { run(); keys.focus(); }); return made; };
    words.append(el("b", "mine", name), el("small", null, hint || (!shown && !state.hidden ? "Opening…" : controls() ? "You control it. Touch its own mouse, and it is let go." : "You see it.")), ...(direct ? [" ", el("small", null, "Straight, in the same network.")] : []));
    const all = [words];
    if (state.private && controls()) { all.push(button("Put it away", () => say({ away: true, on: shown }))); }
    if (state.may) { all.push(button(controls() ? "Only look" : "Control", () => say({ control: !controls() }), controls() ? null : "main")); }
    if (state.screens > 1) { all.push(button("Next screen", () => say({ screen: ((state.at || 0) + 1) % state.screens }))); }
    all.push(button("Stop everything there", () => say({ stop: true })), button("Close", () => { const was = id; close(""); post("visit-end", String(was)); }));
    head.replaceChildren(...all);
    board.classList.toggle("steers", controls());
    board.hidden = !shown || state.hidden === true;
    $("visithidden").hidden = state.hidden !== true;
  }
  function close(why) {
    id = 0;
    out = [];
    press = null;
    paint.clearRect(0, 0, board.width, board.height);
    $("visit").hidden = true;
    $("app").inert = false;
    if (why) { note(why); }
  }
  async function open(to, called, steer) {
    note("Your computer asks for your password or finger first.");
    let answer;
    try { answer = await fetch(base + "cloud-visit", { method: "POST", body: to, cache: "no-store" }); } catch (_) { return note("Mikuda does not answer."); }
    const said = await answer.text();
    if (!answer.ok) { return note(said); }
    (name = called, state = {}, shown = 0, wish = steer, hint = "", out = [], direct = false);
    id = Number(said);
    $("visit").hidden = false;
    $("app").inert = true;
    draw();
    keys.focus();
    follow(id);
  }
  return { open };
})();
