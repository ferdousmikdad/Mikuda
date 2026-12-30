/* Workflows: jobs of steps that are kept. A list of blocks, one after the
   other, and what each step of the last runs brought. */
const flowsPage = (() => {
  const KINDS = [["get", "Get"], ["think", "Think"], ["check", "Check"], ["do", "Do"]];
  const HINTS = { get: "Read my new mail", think: "Sum it up in five short lines", check: "Is anything here urgent?", do: "Put it in Notion as a new page" };
  const NEXT = "m9 6 6 6-6 6", UP = "m6 14 6-6 6 6", DOWN = "m6 10 6 6 6-6", GONE = "M6 6l12 12M18 6 6 18";
  const IDEAS = [
    ["Morning mail", "What matters in my mail, once a day.", [0, 1, 2, 3, 4, 5, 6], 480, [["get", "Check my mail"], ["think", "Sum it up in five short lines, the most important first"]]],
    ["Plan my week", "My open tasks, put in a good order.", [0], 540, [["think", "Look at my planner and make a short plan for this week, the most important first"]]],
    ["Watch a price", "Tells me when it is low enough.", [0, 1, 2, 3, 4, 5, 6], 600, [["get", "Open the page https://… and read the price"], ["check", "Is the price lower than 100?"], ["think", "Say in one sentence what it costs now"]]],
    ["Write a post", "From an idea to a text that waits for me.", null, null, [["get", "Find three new articles about …"], ["think", "Write a short post about them in my own way of speaking"], ["check", "Is every fact in it from the articles?"]]],
    ["Evening report", "What was done today, and what is next.", [0, 1, 2, 3, 4], 1080, [["think", "Look at my planner and tell me in four short lines what is left and what comes tomorrow"]]],
  ];
  let got = null, last = "", form = null, timer = null;
  const date = (day, how) => new Intl.DateTimeFormat(document.documentElement.lang === "bn" ? "bn-BD" : "en-GB", { timeZone: "UTC", ...how }).format(day * 86400000);
  const kindName = (kind) => (KINDS.find(([one]) => one === kind) || KINDS[1])[1];
  const person = (id) => got.people.find((one) => one.id === (id || "mikuda")) || got.people[0];
  async function send(what, body) {
    if (await post(what, body)) { await load(true); return true; }
    return false;
  }
  function chain(steps) {
    const line = el("div", "chain");
    steps.forEach((step, at) => {
      if (at) { line.append(icon(NEXT)); }
      const chip = el("span", "pchip", kindName(step.kind));
      chip.title = step.what;
      line.append(chip);
    });
    return line;
  }
  function draw() {
    if (!got || form) { return; }
    const body = $("flowsbody"), top = el("div", "plantop"), title = el("div", "grow"), add = smallButton("New workflow", () => edit({ name: "", steps: [{ kind: "get", who: "", what: "" }] }), "main");
    title.append(el("h2", "", "Workflows"), el("span", "quiet", "A job of a few steps that is kept. Run it with a click, or let it come back by itself."));
    add.prepend(icon(PLUS));
    top.append(title, add);
    body.replaceChildren(top);
    if (got.flows.length) {
      const list = el("div", "flowlist");
      for (const flow of got.flows) { list.append(flowCard(flow)); }
      body.append(list);
    }
    const ideas = el("div", "flowlist");
    for (const [name, sub, days, at, steps] of IDEAS) {
      const box = el("div", "plancard"), row = el("div", "row"), made = steps.map(([kind, what]) => ({ kind, who: "", what: inOwn(what) }));
      box.append(el("h3", "", name), el("p", "quiet small", sub), chain(made));
      row.append(smallButton("Use it", () => edit({ name: inOwn(name), steps: made, when: days ? { days, at, on: false } : null }), "small"));
      box.append(row);
      ideas.append(box);
    }
    body.append(el("h3", "", got.flows.length ? "Ideas" : "Begin with one of these"), ideas);
  }
  function flowCard(flow) {
    const box = el("div", "plancard"), top = el("div", "cardtop"), row = el("div", "row"), run = flow.runs[0];
    top.append(el("h3", "grow mine", flow.name), el("span", "state " + (flow.when && flow.when.on ? "ok" : "off"), flow.when && flow.when.on ? "On" : flow.when ? "Off" : "By click"));
    box.append(top, chain(flow.steps));
    const said = el("p", "quiet small");
    said.append(el("span", "", flow.when ? flow.when.said : "Only when you press Run"));
    if (flow.when && flow.when.on) { said.append(" · ", el("span", "", "Next:"), " " + flow.when.next); }
    box.append(said);
    if (run) {
      const line = el("p", "quiet small");
      line.append(el("span", run.how === "finished" ? "dot" : "dot bad"), el("span", "", "Last run"), " " + date(run.day, { day: "numeric", month: "short" }) + ", " + timeText(run.at));
      box.append(line);
    }
    row.append(smallButton("Run", () => send("flow-run", flow.id), "small"), smallButton("Open", () => edit(flow), "small"));
    box.append(row);
    return box;
  }

  /* One workflow, on the whole page. */
  function edit(flow) {
    form = flow;
    const body = $("flowsbody"), box = el("form", "planform"), name = el("input", "title"), blocks = el("div"), when = { days: [], at: null, on: false, ...(flow.when || {}) };
    const steps = flow.steps.map((step) => ({ ...step }));
    name.value = flow.name;
    name.placeholder = "Name of the workflow";
    name.setAttribute("aria-label", "Name of the workflow");
    name.maxLength = 60;
    function pick(label, all, now, then) {
      const select = el("select");
      select.setAttribute("aria-label", label);
      select.append(...all.map(([value, words]) => new Option(words, value)));
      select.value = now;
      select.addEventListener("change", () => then(select.value));
      return select;
    }
    function drawSteps() {
      blocks.replaceChildren();
      steps.forEach((step, at) => {
        const block = el("div", "block"), inside = el("div", "inside"), line = el("div", "line"), what = el("textarea"), side = el("div", "row");
        what.value = step.what;
        what.rows = 2;
        what.maxLength = 1000;
        what.placeholder = inOwn(HINTS[step.kind]);
        what.setAttribute("aria-label", "What this step does");
        what.addEventListener("input", () => { step.what = what.value; });
        line.append(pick("Kind of step", KINDS.map(([kind, words]) => [kind, inOwn(words)]), step.kind, (to) => { step.kind = to; what.placeholder = inOwn(HINTS[to]); }));
        line.append(pick("Who does it", got.people.map((one) => [one.id === "mikuda" ? "" : one.id, one.name]), step.who, (to) => { step.who = to; }));
        inside.append(line, what);
        const mark = (path, label, then, off) => { const button = smallButton("", then, "icon"); button.append(icon(path)); button.title = label; button.setAttribute("aria-label", label); button.disabled = off; return button; };
        const swap = (to) => { [steps[at], steps[to]] = [steps[to], steps[at]]; drawSteps(); };
        side.append(mark(UP, "Earlier", () => swap(at - 1), at === 0), mark(DOWN, "Later", () => swap(at + 1), at === steps.length - 1), mark(GONE, "Take this step out", () => { steps.splice(at, 1); drawSteps(); }, steps.length === 1));
        block.append(el("span", "number", String(at + 1)), inside, side);
        blocks.append(block);
      });
    }
    drawSteps();
    const more = smallButton("Add a step", () => { if (steps.length < 10) { steps.push({ kind: "think", who: "", what: "" }); drawSteps(); blocks.lastElementChild.querySelector("textarea").focus(); } });
    more.prepend(icon(PLUS));
    const clockbox = el("div", "field", "When"), days = el("div", "daypick"), at = el("input");
    at.type = "time";
    at.value = timeText(when.at);
    at.setAttribute("aria-label", "Time");
    for (let day = 0; day < 7; day++) {
      const button = el("button", "", date(4 + day, { weekday: "short" }));
      button.type = "button";
      button.setAttribute("aria-pressed", when.days.includes(day) ? "true" : "false");
      button.addEventListener("click", () => {
        when.days = when.days.includes(day) ? when.days.filter((one) => one !== day) : [...when.days, day];
        button.setAttribute("aria-pressed", when.days.includes(day) ? "true" : "false");
      });
      days.append(button);
    }
    clockbox.append(days, at, el("span", "quiet small", "Choose no day, and it only runs when you press Run."));
    async function save(on, start) {
      const made = { id: flow.id || "", name: name.value, steps, days: when.days, at: timeNumber(at.value), on, start: !!start };
      if (await post("flow-save", JSON.stringify(made))) { close(); }
    }
    const top = el("div", "plantop"), foot = el("div", "row wrap"), turn = smallButton("", () => save(true), "");
    top.append(smallButton("‹ " + inOwn("Back"), close), el("h2", "grow", flow.id ? "Workflow" : "New workflow"));
    turn.append(el("span", "", when.on ? "Save, it stays on" : "Save and turn on"));
    if (got.brain) { turn.append(" · ", el("span", "mine", got.brain)); }
    const keep = el("button", "main", when.on ? "Save and turn off" : "Save");
    keep.type = "submit";
    foot.append(when.on ? turn : keep, when.on ? keep : turn, smallButton("Save and run", () => save(when.on, true)), el("span", "grow"));
    if (when.on) { keep.className = ""; turn.className = "main"; }
    if (flow.id) { foot.append(sureButton("Delete", async () => { if (await post("flow-forget", flow.id)) { close(); } })); }
    box.append(name, blocks, more, clockbox, el("p", "quiet small", "Get and Do use your connected apps first, then web pages in Mikuda's own Chrome window. Never your mouse. What others would see waits for your click. A Check that says no ends the run."), foot);
    box.addEventListener("submit", (event) => { event.preventDefault(); save(false); });
    if (flow.id && flow.runs.length) { box.append(runs(flow)); }
    body.replaceChildren(top, box);
    if (!flow.id && !flow.name) { name.focus(); }
  }
  function runs(flow) {
    const box = el("div", "plancard runs");
    box.append(el("h3", "", "Last runs"));
    flow.runs.forEach((run, index) => {
      const one = el("details"), line = el("summary"), list = el("ol");
      one.open = index === 0;
      line.append(el("span", run.how === "finished" ? "dot" : "dot bad"), date(run.day, { weekday: "short", day: "numeric", month: "short" }) + ", " + timeText(run.at));
      run.steps.forEach((step) => list.append(el("li", "mine", step.said)));
      one.append(line, list);
      if (run.waits.length) { const waits = el("p", "quiet small"); waits.append(el("span", "", "Waits for your click:"), " ", el("span", "mine", run.waits.join("; "))); one.append(waits); }
      box.append(one);
    });
    return box;
  }
  function close() { form = null; draw(); load(true); }
  async function load(always) {
    const now = await get("flows");
    if (!now) { return; }
    const words = JSON.stringify(now);
    if (!always && words === last) { return; }
    last = words;
    got = now;
    draw();
  }
  function enter() {
    form = null;
    load(true);
    clearInterval(timer);
    timer = setInterval(() => { if (place !== "flows") { clearInterval(timer); return; } load(false); }, 3000);
  }
  return { open: enter };
})();
