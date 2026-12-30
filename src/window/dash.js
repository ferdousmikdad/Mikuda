/* The dashboard: small cards the user keeps in view. All of it is drawn here
   from plain words and numbers. */
const dashPage = (() => {
  const LOOKS = [["auto", "Mikuda chooses"], ["number", "Number"], ["chart", "Chart"], ["list", "List"], ["note", "Note"]];
  const IDEAS = ["How many new mails do I have, and from whom?", "What is on my calendar today?", "Gold price today in Bangladesh", "Weather in my town for the next 5 days", "Which open tasks are the most important this week?"];
  const AGAIN = "M20 12a8 8 0 1 1-2.4-5.7M20 4v4.5h-4.5", MORE = "M5.5 12v.1M12 12v.1M18.5 12v.1";
  let got = null, last = "", form = null, menu = "", timer = null;
  const tongueNow = () => document.documentElement.lang === "bn" ? "bn-BD" : "en-GB";
  const date = (day, how) => new Intl.DateTimeFormat(tongueNow(), { timeZone: "UTC", ...how }).format(day * 86400000);
  const number = (many) => new Intl.NumberFormat(tongueNow(), { notation: Math.abs(many) >= 100000 ? "compact" : "standard", maximumFractionDigits: 2 }).format(many);
  const dayText = (day) => day === got.today ? inOwn("Today") : day === got.today + 1 ? inOwn("Tomorrow") : day === got.today - 1 ? inOwn("Yesterday") : date(day, { weekday: "short", day: "numeric", month: "short" });
  const when = (one) => one.day == null ? "" : dayText(one.day) + (one.at == null ? "" : " " + timeText(one.at));
  async function send(what, body) {
    if (await post(what, body)) { menu = ""; await load(true); return true; }
    return false;
  }
  function draw() {
    if (!got || form) { return; }
    const body = $("dashbody"), top = el("div", "plantop"), title = el("div", "grow"), add = smallButton("Add a card", () => edit({}), "main"), asked = got.cards.some((card) => !card.live);
    title.append(el("span", "quiet", date(got.today, { weekday: "long", day: "numeric", month: "long" })));
    add.prepend(icon(PLUS));
    if (asked) { const all = smallButton("Read all again", () => send("dash-run", "all")); all.prepend(icon(AGAIN)); all.disabled = !!got.reading; top.append(title, all, add); } else { top.append(title, add); }
    const grid = el("div", "dashgrid");
    got.cards.forEach((card, at) => grid.append(cardBox(card, at)));
    body.replaceChildren(top);
    if (got.cards.length) { body.append(grid); } else { const none = el("div", "plancard"); none.append(el("p", "quiet", "Nothing here yet. Add a card, or say \"put my new mails on my dashboard\".")); body.append(none); }
  }
  function cardBox(card, at) {
    const box = el("section", "plancard dashcard" + (card.wide ? " wide" : "")), top = el("div", "cardtop"), shown = card.shown, reading = got.reading === card.id;
    const more = el("button", "icon"), known = !card.live;
    box.setAttribute("aria-label", card.title);
    top.append(el("h3", "grow" + (known ? " mine" : ""), card.title));
    if (shown && shown.count) { top.append(el("span", "pchip high", number(shown.count))); }
    if (known) {
      const again = el("button", "icon" + (reading ? " turns" : ""));
      again.type = "button";
      again.title = "Read it again";
      again.setAttribute("aria-label", "Read it again");
      again.disabled = !!got.reading;
      again.append(icon(AGAIN));
      again.addEventListener("click", () => send("dash-run", card.id));
      top.append(again);
    }
    more.type = "button";
    more.title = "More";
    more.setAttribute("aria-label", "More");
    more.setAttribute("aria-expanded", menu === card.id ? "true" : "false");
    more.append(icon(MORE));
    more.addEventListener("click", () => { menu = menu === card.id ? "" : card.id; draw(); });
    top.append(more);
    box.append(top);
    if (menu === card.id) {
      const row = el("div", "row dashmenu");
      if (known) { row.append(smallButton("Change", () => edit(card), "small")); }
      row.append(smallButton(card.wide ? "Small" : "Wide", () => send("dash-wide", card.id), "small"));
      if (at) { row.append(smallButton("To the front", () => send("dash-front", card.id), "small")); }
      if (at < got.cards.length - 1) { row.append(smallButton("To the back", () => send("dash-back", card.id), "small")); }
      row.append(smallButton("Take it off", () => send("dash-forget", card.id), "small danger plain"));
      box.append(row);
    }
    const inside = el("div", "dashin");
    if (shown) { fill(inside, card, shown); }
    if (!inside.children.length) { inside.append(el("p", "quiet small", reading ? "Reading …" : known ? "Not read yet." : "Nothing here now.")); }
    box.append(inside);
    if (known) {
      const foot = el("div", "dashfoot quiet small");
      if (reading) { foot.append(el("span", "pchip now", "Reading")); }
      else if (card.why) { const bad = el("span", "bad"); bad.append(el("span", "", "The last reading did not work:"), " ", el("span", "mine", card.why)); foot.append(bad); }
      if (card.at) { foot.append(el("span", "", when({ day: card.at[0], at: card.at[1] }))); }
      if (card.when && card.when.on) { const next = el("span"); next.append(el("span", "", "Next:"), " ", el("span", "", card.when.next)); foot.append(next); }
      if (foot.children.length) { box.append(foot); }
    } else if (shown && shown.place) {
      const open = smallButton("Open", () => go(shown.place), "small plain dashopen");
      box.append(open);
    }
    return box;
  }
  function fill(inside, card, shown) {
    const only = card.look;
    if (shown.number && (only === "auto" || only === "number" || !shown.points || !shown.points.length && !shown.items.length)) {
      const line = el("div", "dashnumber"), big = el("b", "mine", card.live ? number(Number(shown.number.value)) : shown.number.value);
      line.append(big, el("span", "quiet", shown.number.label));
      inside.append(line);
      if (card.live === "open" && shown.late) { const late = el("span", "bad small"); late.append(number(shown.late) + " ", el("span", "", "Overdue")); inside.append(late); }
      if (!shown.number.sure) { const chip = el("span", "pchip", "Counted by the AI"); chip.title = "This number does not stand in what was read. The AI counted it."; inside.append(chip); }
      if (card.values && card.values.length > 1) { inside.append(over(card.values)); }
    }
    if (shown.points && shown.points.length && only !== "number" && only !== "note") { inside.append(card.live && shown.points.every((one) => !one.value) ? el("p", "quiet small", "Nothing in the last 14 days.") : chart(shown.points)); }
    if (shown.bars) {
      for (const one of shown.bars) {
        const row = el("div", "dashbar"), bar = el("span", "pbar" + (one.all && one.done === one.all ? " all" : "")), part = el("i");
        part.style.width = (one.all ? Math.round(100 * one.done / one.all) : 0) + "%";
        bar.append(part);
        row.append(el("span", "pdot p" + one.colour), el("span", "grow mine", one.what), bar, el("span", "quiet small", one.done + " / " + one.all));
        inside.append(row);
      }
    }
    if (shown.items && shown.items.length && only !== "number" && only !== "note") {
      const list = el("div", "dashlist");
      for (const one of shown.items) {
        const row = el("div", "dashitem");
        row.append(el("span", "grow mine", one.what));
        if (one.bad) { row.append(el("span", "pchip bad", "Did not work")); }
        const late = one.day != null && one.day < got.today && card.live === "deadlines";
        const more = one.day != null ? when(one) : one.more;
        if (more) { row.append(el("span", "pdue" + (late ? " late" : one.day != null ? "" : " mine"), more)); }
        list.append(row);
      }
      inside.append(list);
    }
    if (shown.note && (only === "auto" || only === "note" || !inside.children.length)) { inside.append(el("p", "mine", shown.note)); }
  }
  /* Bars from zero, with the numbers under the pointer and for a reader. */
  function chart(points) {
    const box = el("div", "dashchart"), bars = el("div", "bars"), tip = el("div", "quiet small tip"), name = (one) => one.day != null ? date(one.day, { day: "numeric", month: "short" }) : one.label;
    const most = Math.max(0, ...points.map((one) => one.value)), least = Math.min(0, ...points.map((one) => one.value)), wide = most - least || 1;
    const guessed = points.some((one) => !one.sure);
    const rest = () => { tip.replaceChildren(el("span", "", "Most:"), " " + number(Math.max(...points.map((one) => one.value)))); };
    bars.setAttribute("role", "img");
    bars.setAttribute("aria-label", points.map((one) => name(one) + ": " + number(one.value)).join("; "));
    for (const one of points) {
      const slot = el("span", "slot"), bar = el("i");
      bar.style.height = one.value ? Math.max(2, 100 * Math.abs(one.value) / wide) + "%" : "0";
      if (least < 0) { bar.style.marginBottom = 100 * (one.value < 0 ? one.value - least : -least) / wide + "%"; }
      slot.append(bar);
      slot.addEventListener("mouseenter", () => { tip.textContent = name(one) + ": " + number(one.value); });
      slot.addEventListener("mouseleave", rest);
      bars.append(slot);
    }
    const ends = el("div", "ends quiet small");
    ends.append(el("span", "mine", name(points[0])), el("span", "mine", name(points[points.length - 1])));
    rest();
    box.append(tip, bars, ends);
    if (guessed) { box.append(el("span", "pchip", "Counted by the AI")); }
    return box;
  }
  /* The same number, each time it was read. */
  function over(values) {
    const some = values.slice(-30), all = some.map((one) => one[2]), low = Math.min(...all), high = Math.max(...all), space = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(space, "svg"), line = document.createElementNS(space, "polyline"), box = el("div", "dashover"), change = all[all.length - 1] - all[all.length - 2];
    svg.setAttribute("viewBox", "0 0 100 28");
    svg.setAttribute("preserveAspectRatio", "none");
    svg.setAttribute("role", "img");
    svg.setAttribute("aria-label", all.map(number).join(", "));
    line.setAttribute("points", all.map((value, at) => (100 * at / (all.length - 1)).toFixed(1) + "," + (high === low ? 14 : 26 - 24 * (value - low) / (high - low)).toFixed(1)).join(" "));
    svg.append(line);
    const words = el("span", "quiet small");
    words.append(el("span", "", "Since the last time:"), " " + (change > 0 ? "+" : "") + number(change));
    box.append(svg, words);
    return box;
  }
  /* The form, over the whole page: a ready card, or a question. */
  function edit(card) {
    form = true;
    menu = "";
    const body = $("dashbody"), top = el("div", "plantop"), box = el("form", "planform"), ask = el("textarea"), title = el("input"), when = { days: [], at: null, ...(card.when || {}) };
    let look = card.look || "auto";
    top.append(smallButton("‹ " + inOwn("Back"), close), el("h2", "grow", card.id ? "Change the card" : "Add a card"));
    body.replaceChildren(top);
    if (!card.id) {
      const free = got.live.filter((one) => !got.cards.some((old) => old.live === one.name));
      if (free.length) {
        const ready = el("div", "planform"), chips = el("div", "row dashready");
        for (const one of free) { chips.append(smallButton(one.title, async () => { if (await post("dash-live", one.name)) { close(); } })); }
        ready.append(el("h3", "", "Ready ones, with no AI"), chips);
        body.append(ready);
      }
      box.append(el("h3", "", "Or ask for your own"));
    }
    const field = (name, what) => { const label = el("label", "", name); label.append(what); return label; };
    ask.value = card.ask || "";
    ask.placeholder = inOwn("What should it show?");
    ask.maxLength = 400;
    ask.required = true;
    title.value = card.title || "";
    title.maxLength = 60;
    title.placeholder = inOwn("Mikuda names it, if you do not");
    box.append(field("What should it show?", ask));
    if (!card.id) {
      const ideas = el("div", "row dashready");
      for (const one of IDEAS) { ideas.append(smallButton(one, () => { ask.value = inOwn(one); ask.focus(); }, "small")); }
      box.append(ideas);
    }
    const how = el("div", "field", "How it looks");
    how.append(pressSeg("How it looks", LOOKS, look, (to) => { look = to; }));
    const clock = el("div", "field", "Read it again by itself"), days = el("div", "daypick"), at = el("input");
    at.type = "time";
    at.value = timeText(when.at);
    at.setAttribute("aria-label", "Time");
    for (let day = 0; day < 7; day++) {
      const button = smallButton(date(4 + day, { weekday: "short" }), () => {
        when.days = when.days.includes(day) ? when.days.filter((one) => one !== day) : [...when.days, day].sort();
        button.setAttribute("aria-pressed", when.days.includes(day) ? "true" : "false");
      });
      button.setAttribute("aria-pressed", when.days.includes(day) ? "true" : "false");
      days.append(button);
    }
    clock.append(days, at, el("span", "quiet small", "Choose no day, and it is read only when you press the round arrow."));
    async function save(on, start) {
      const made = { id: card.id || "", title: title.value, ask: ask.value, look, days: when.days, at: timeNumber(at.value), on, start };
      if (await post("dash-save", JSON.stringify(made))) { close(); }
    }
    const row = el("div", "row"), on = smallButton("", () => save(true, true));
    on.append(el("span", "", when.on ? "Save, it stays on" : "Save and turn on"), got.brain ? " · " + got.brain : "");
    row.append(el("button", "main", "Save and read it"), on);
    if (card.id) { row.append(smallButton("Save", () => save(false, false))); }
    box.append(field("Title", title), how, clock, el("p", "quiet small", "It only reads: your connected apps first, then web pages in Mikuda's own Chrome window. It sends and changes nothing. What it read goes to the AI you chose, and stays on the card on this computer."), row);
    box.addEventListener("submit", (event) => { event.preventDefault(); save(!!when.on, true); });
    body.append(box);
    ask.focus();
  }
  function close() { form = null; load(true); }
  async function load(always) {
    const now = await get("dash");
    if (!now || form) { return; }
    const same = JSON.stringify({ ...now, minute: 0 });
    if (!always && same === last) { return; }
    last = same;
    got = now;
    draw();
  }
  function open() {
    form = null;
    load(true);
    clearInterval(timer);
    timer = setInterval(() => { if (place !== "dash") { clearInterval(timer); return; } load(false); }, 3000);
  }
  return { open };
})();
