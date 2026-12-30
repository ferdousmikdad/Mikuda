/* The work page: what needs the user, who works now, what comes next, and
   what was done today. */
const workPage = (() => {
  let got = null, last = "", timer = null, waits = [], waitsSeen = "", all = false;
  const tongueNow = () => document.documentElement.lang === "bn" ? "bn-BD" : "en-GB";
  const date = (day, how) => new Intl.DateTimeFormat(tongueNow(), { timeZone: "UTC", ...how }).format(day * 86400000);
  const number = (many) => new Intl.NumberFormat(tongueNow()).format(many);
  const dayText = (day) => day === got.today ? "Today" : day === got.today + 1 ? "Tomorrow" : date(day, { weekday: "short", day: "numeric", month: "short" });
  function card(title, many) {
    const box = el("section", "plancard"), top = el("div", "cardtop");
    top.append(el("h3", "", title));
    if (many) { top.append(el("span", "pchip", number(many))); }
    box.setAttribute("aria-label", title);
    box.append(top);
    return box;
  }
  const none = (box, words) => box.append(el("p", "quiet small", words));
  async function press(what, body) { if (await post(what, body)) { load(true); } }
  function draw() {
    const body = $("workbody"), top = el("div", "plantop"), title = el("div", "grow"), columns = el("div", "plancols"), left = el("div"), right = el("div");
    title.append(el("span", "quiet", "What needs you, who works now, and what comes next."));
    top.append(title);
    const needs = card("Needs you", waits.length + got.check.length);
    if (waits.length) { const list = el("div", "list"); list.append(...waits); needs.append(list); }
    for (const one of got.check) {
      const item = el("div", "item"), row = el("div", "itemrow"), who = el("span", "sub");
      who.append(el("span", "mine", one.who), " · ", el("span", "", "To check"));
      row.append(smallButton("It is done", () => press("plan-step", one.id + "\ndone"), "small main"), smallButton("Again", () => press("plan-start", one.id), "small"));
      item.append(el("span", "what mine", one.what), who, el("span", "workresult mine", one.result), row);
      needs.append(item);
    }
    if (!waits.length && !got.check.length) { none(needs, "Nothing waits for you."); }
    const done = card("Done today", got.done.length);
    for (const one of got.done.slice(0, all ? undefined : 8)) {
      const row = el("div", "workrow"), words = el("div", "grow"), bad = one.how !== "finished";
      words.append(el("span", "what mine", one.what));
      if (one.said) { words.append(el("span", "sub mine", one.said)); }
      row.append(el("span", "workdot" + (bad ? " bad" : " good")), words);
      if (bad) { row.append(el("span", "pchip bad", one.how === "stopped" ? "Stopped" : "Did not work")); }
      row.append(el("span", "pdue", timeText(one.at)));
      done.append(row);
    }
    if (!got.done.length) { none(done, "Nothing yet today."); }
    const foot = el("div", "row");
    if (got.done.length > 8) { foot.append(smallButton(all ? "Show less" : "See all", () => { all = !all; draw(); }, "small")); }
    foot.append(smallButton("Open the history", () => go("past"), "small plain"));
    done.append(foot);
    left.append(needs, done);
    const now = card("Working now", got.crew.length);
    if (got.main) {
      const row = el("div", "workrow"), words = el("div", "grow");
      words.append(el("b", "", "Mikuda"));
      if (got.main.task) { words.append(el("span", "what mine", got.main.task)); }
      if (got.main.step) { words.append(el("span", "sub", got.main.step)); }
      row.append(faceImage({ name: "Mikuda", face: "bare-idle" }), words, el("span", "pchip now", got.main.asks ? "Asks you" : got.main.paused ? "Paused" : "Working"), smallButton("Stop", () => press("stop", ""), "small"));
      now.append(row);
    }
    for (const one of got.crew) {
      const row = el("div", "workrow"), words = el("div", "grow"), helper = team.helpers.find((other) => other.id === one.id);
      words.append(el("b", "mine", one.name));
      if (one.step) { words.append(el("span", "sub", one.step)); }
      row.append(faceImage({ name: one.name, face: helper ? "bare-expert-" + helper.face + "-idle" : "bare-idle" }), words, el("span", "pchip now", "Working"), smallButton("Stop", () => press("crew-stop", String(one.number)), "small"));
      now.append(row);
    }
    if (!got.main && !got.crew.length) { none(now, "Nobody works now."); }
    const next = card("Comes next", got.next.length);
    for (const one of got.next) {
      const row = el("div", "workrow"), words = el("div", "grow");
      words.append(el("span", "what mine", one.what), el("span", "sub" + (one.who ? " mine" : ""), one.who || one.kind));
      row.append(words);
      if (one.id) { row.append(smallButton("Start", () => press("plan-start", one.id), "small")); }
      if (one.day != null) { const due = el("span", "pdue" + (one.id && one.day < got.today ? " late" : "")); due.append(el("span", "", dayText(one.day)), one.at == null ? "" : " " + timeText(one.at)); row.append(due); }
      next.append(row);
    }
    if (!got.next.length) { none(next, "Nothing is planned for today or tomorrow."); }
    right.append(now, next);
    columns.append(left, right);
    body.replaceChildren(top, columns);
  }
  async function load(always) {
    const now = await get("work"), day = await get("day");
    if (!now || !day) { return; }
    const seen = JSON.stringify(day.waiting), words = $("workbody").contains(document.activeElement) && ["TEXTAREA", "INPUT"].includes(document.activeElement.tagName);
    // Words the user is changing are never drawn over.
    if (words && !always) { return; }
    const same = JSON.stringify(now);
    if (!always && same === last && seen === waitsSeen) { return; }
    if (always || seen !== waitsSeen) { waits = await waitItems(day, () => load(true)); }
    last = same;
    waitsSeen = seen;
    got = now;
    draw();
  }
  function open() {
    all = false;
    loadAgents();
    load(true);
    clearInterval(timer);
    timer = setInterval(() => { if (place !== "work") { clearInterval(timer); return; } load(false); }, 2000);
  }
  return { open };
})();
