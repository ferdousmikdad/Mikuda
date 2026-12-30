/* The Planner: the whole plan on one page. An overview, a board, a list, and
   what comes back every day. */
const PLUS = "M12 5v14M5 12h14";
/* Words of Mikuda's own in the language that was chosen. */
const inOwn = (words) => (typeof bangla !== "undefined" && bangla && bangla[words]) || words;
/* The faces a task or a step can be given to. */
function faceImage(one) {
  const image = el("img", "pface");
  image.alt = "";
  image.title = one.name;
  image.src = base + "face/" + one.face;
  return image;
}
function pressSeg(label, all, now, then) {
  const box = el("div", "seg");
  box.setAttribute("role", "group");
  box.setAttribute("aria-label", label);
  for (const [value, words] of all) {
    const button = smallButton(words, () => {
      for (const other of box.children) { other.setAttribute("aria-pressed", other === button ? "true" : "false"); }
      then(value);
    });
    button.setAttribute("aria-pressed", value === now ? "true" : "false");
    box.append(button);
  }
  return box;
}
const timeText = (at) => at == null ? "" : String(Math.floor(at / 60)).padStart(2, "0") + ":" + String(at % 60).padStart(2, "0");
const timeNumber = (text) => { const [hour, minute] = text.split(":").map(Number); return text ? hour * 60 + minute : null; };

const plannerPage = (() => {
  const DAY = 86400000, WEEK = 7;
  const COLUMNS = [["todo", "To do"], ["doing", "Doing"], ["check", "To check"], ["done", "Done"]];
  let got = null, last = "", tab = "overview", mine = "upcoming", project = "", editing = null, held = false, timer = null, asked = 0;
  const date = (day, how) => new Intl.DateTimeFormat(document.documentElement.lang === "bn" ? "bn-BD" : "en-GB", { timeZone: "UTC", ...how }).format(day * DAY);
  const person = (id) => got.people.find((one) => one.id === id);
  const projectOf = (id) => got.projects.find((one) => one.id === id);
  const open = () => got.tasks.filter((task) => task.done == null);
  const late = (task) => task.done == null && task.day != null && task.day < got.today;
  const fits = (task) => !project || task.project === project;
  const sorted = (tasks) => [...tasks].sort((a, b) => (a.day ?? 1e9) - (b.day ?? 1e9) || (a.at ?? 1441) - (b.at ?? 1441) || (b.level === "high") - (a.level === "high"));
  const works = () => state === "running" || state === "asking";
  async function send(what, body) {
    if (await post(what, body)) { await load(true); return true; }
    return false;
  }

  function dot(id) { const one = projectOf(id); return el("span", "pdot" + (one ? " p" + one.colour : "")); }
  function due(task) {
    const made = el("span", "pdue" + (late(task) ? " late" : ""));
    if (task.day == null) { return made; }
    const away = task.day - got.today;
    made.append(el("span", "", away === 0 ? "Today" : away === 1 ? "Tomorrow" : away === -1 ? "Yesterday" : date(task.day, away > 0 && away < WEEK ? { weekday: "long" } : { day: "numeric", month: "short" })));
    if (task.at != null) { made.append(" " + timeText(task.at)); }
    return made;
  }
  function tick(task) {
    const button = el("button", "tick");
    button.type = "button";
    button.setAttribute("role", "checkbox");
    button.setAttribute("aria-checked", task.done == null ? "false" : "true");
    button.setAttribute("aria-label", task.done == null ? "Done" : "Not done");
    button.title = button.getAttribute("aria-label");
    button.append(icon("m5 12.5 4.5 4.5L19 7.5"));
    button.addEventListener("click", () => send("plan-step", task.id + "\n" + (task.done == null ? "done" : task.stage)));
    return button;
  }
  function row(task) {
    const line = el("div", "ptask" + (task.done == null ? "" : " over")), who = person(task.who), title = el("button", "open mine", task.what);
    title.type = "button";
    title.title = task.what;
    title.addEventListener("click", () => edit(task));
    line.append(tick(task), dot(task.project), title);
    if (task.failed) { line.append(el("span", "pchip bad", "Did not work")); }
    else if (task.done == null && task.stage === "doing") { line.append(el("span", "pchip now", "Doing")); }
    else if (task.done == null && task.stage === "check") { line.append(el("span", "pchip high", "To check")); }
    if (task.level === "high" && task.done == null) { line.append(el("span", "pchip high", "High")); }
    if (who) { line.append(faceImage(who)); }
    line.append(due(task));
    return line;
  }
  function nothing(box, words) { const said = el("p", "quiet small", words); box.append(said); }

  /* The head, the same on every tab but the form. */
  function head() {
    const top = el("div", "plantop"), title = el("div", "grow"), hour = new Date().getHours();
    title.append(el("h2", "", hour < 12 ? "Good morning" : hour < 18 ? "Good afternoon" : "Good evening"), el("span", "quiet", date(got.today, { weekday: "long", day: "numeric", month: "long" })));
    const add = smallButton("New task", () => edit({}), "main"), more = smallButton("New project", () => editProject({}));
    add.prepend(icon(PLUS));
    top.append(title, more, add);
    const bar = el("div", "planbar");
    bar.append(pressSeg("Planner", [["overview", "Overview"], ["board", "Board"], ["list", "List"], ["every", "Every day"]], tab, (to) => { tab = to; draw(); }));
    if (tab === "board" || tab === "list") {
      const pick = el("select"), line = el("form", "quickadd"), words = el("input");
      pick.setAttribute("aria-label", "Project");
      pick.append(new Option(inOwn("All projects"), ""), ...got.projects.map((one) => new Option(one.name, one.id)));
      pick.value = project;
      pick.addEventListener("change", () => { project = pick.value; draw(); });
      words.id = "newtaskwords";
      words.placeholder = "New task, by Friday";
      words.setAttribute("aria-label", "New task");
      line.append(words, el("button", "", "Add"));
      line.addEventListener("submit", async (event) => {
        event.preventDefault();
        if (words.value.trim() && await post("task-add", words.value.trim())) { words.value = ""; await load(true); $("newtaskwords").focus(); }
      });
      bar.append(pick, line);
    }
    $("planhead").replaceChildren(top, bar);
  }

  /* Overview */
  function ring(part, look) {
    const space = "http://www.w3.org/2000/svg", svg = document.createElementNS(space, "svg"), around = 2 * Math.PI * 18;
    svg.setAttribute("viewBox", "0 0 44 44");
    svg.setAttribute("class", "ring " + look);
    svg.setAttribute("aria-hidden", "true");
    for (const name of ["", "part-of"]) {
      const circle = document.createElementNS(space, "circle");
      for (const [key, value] of [["cx", 22], ["cy", 22], ["r", 18]]) { circle.setAttribute(key, value); }
      if (name) {
        if (!part) { continue; }
        circle.setAttribute("class", name);
        circle.setAttribute("stroke-dasharray", around * Math.min(1, part) + " " + around);
      }
      svg.append(circle);
    }
    return svg;
  }
  function tile(name, many, part, look) {
    const box = el("div", "plantile"), words = el("div", "grow");
    words.append(el("b", many ? look : "", new Intl.NumberFormat(document.documentElement.lang === "bn" ? "bn-BD" : "en-GB").format(many)), el("span", "quiet small", name));
    box.append(words, ring(part, look));
    return box;
  }
  function progress(one) {
    const all = got.tasks.filter((task) => task.project === one.id), done = all.filter((task) => task.done != null).length;
    return { all, done, part: all.length ? done / all.length : 0 };
  }
  function overview(body) {
    const now = open(), lates = now.filter(late), done = got.tasks.filter((task) => task.done != null && task.done > got.today - WEEK);
    const active = got.projects.filter((one) => now.some((task) => task.project === one.id));
    const tiles = el("div", "plantiles");
    tiles.append(
      tile("Active projects", active.length, active.length ? active.reduce((sum, one) => sum + progress(one).part, 0) / active.length : 0, ""),
      tile("Open tasks", now.length, now.length ? now.filter((task) => task.stage !== "todo").length / now.length : 0, ""),
      tile("Done in 7 days", done.length, done.length ? done.length / (done.length + now.length) : 0, "good"),
      tile("Overdue", lates.length, now.length ? lates.length / now.length : 0, "bad"));
    const columns = el("div", "plancols"), left = el("div"), right = el("div");
    const list = el("div", "plancard"), top = el("div", "cardtop");
    top.append(el("h3", "grow", "Tasks"), pressSeg("Tasks", [["upcoming", "Upcoming"], ["late", "Overdue"], ["done", "Done"]], mine, (to) => { mine = to; draw(); }));
    list.append(top);
    const some = mine === "late" ? sorted(lates) : mine === "done" ? [...done].sort((a, b) => b.done - a.done) : sorted(now.filter((task) => !late(task)));
    for (const task of some.slice(0, 9)) { list.append(row(task)); }
    if (!some.length) { nothing(list, mine === "late" ? "Nothing is overdue." : mine === "done" ? "Nothing was done in the last 7 days." : "Nothing is planned. Add a task, or ask any helper to plan something."); }
    if (some.length > 9) { const more = smallButton("See all", () => { tab = "list"; project = ""; draw(); }, "plain"); list.append(more); }
    left.append(list);
    if (got.projects.length) {
      const box = el("div", "plancard");
      box.append(el("h3", "", "Project progress"));
      for (const one of got.projects) { box.append(projectRow(one)); }
      left.append(box);
    }
    const soon = el("div", "plancard");
    soon.append(el("h3", "", "Upcoming deadlines"));
    const days = sorted(now.filter((task) => task.day != null && task.day >= got.today && task.day <= got.today + WEEK));
    for (const [name, from, to] of [["Today", 0, 0], ["Tomorrow", 1, 1], ["This week", 2, WEEK]]) {
      const inside = days.filter((task) => task.day - got.today >= from && task.day - got.today <= to);
      if (inside.length) { soon.append(el("div", "pgroup", name), ...inside.slice(0, 6).map(row)); }
    }
    if (!days.length) { nothing(soon, "No deadline in the next 7 days."); }
    const team = el("div", "plancard");
    team.append(el("h3", "", "Who does what"));
    for (const one of got.people) {
      const theirs = now.filter((task) => task.who === one.id);
      if (!theirs.length) { continue; }
      const line = el("div", "ptask"), doing = theirs.find((task) => task.stage === "doing");
      line.append(faceImage(one), el("span", "mine", one.name), el("span", "grow quiet small mine", (doing || sorted(theirs)[0]).what), el("span", "pchip" + (doing ? " now" : ""), String(theirs.length)));
      team.append(line);
    }
    if (team.children.length === 1) { nothing(team, "Give a task to Mikuda or a helper, and it shows here."); }
    right.append(soon, team);
    columns.append(left, right);
    body.append(tiles, columns);
  }
  function projectRow(one) {
    const line = el("button", "projrow"), name = el("span", "name"), bar = el("span", "pbar"), fill = el("i"), faces = el("span", "faces"), sum = progress(one);
    line.type = "button";
    name.append(el("span", "pdot p" + one.colour), el("span", "mine", one.name));
    fill.style.width = Math.round(sum.part * 100) + "%";
    bar.classList.toggle("all", sum.part === 1);
    bar.append(fill);
    const when = el("span", "pdue" + (one.day != null && one.day < got.today && sum.part < 1 ? " late" : ""), one.day == null ? "" : date(one.day, { day: "numeric", month: "short" }));
    for (const id of new Set(sum.all.map((task) => task.who).filter(Boolean))) { const who = person(id); if (who) { faces.append(faceImage(who)); } }
    line.append(name, bar, el("span", "quiet small", sum.done + " / " + sum.all.length), when, faces);
    line.addEventListener("click", () => editProject(one));
    return line;
  }

  /* Board */
  function card(task) {
    const box = el("div", "pcard"), foot = el("div", "foot"), who = person(task.who), of = projectOf(task.project), title = el("button", "title mine", task.what);
    title.type = "button";
    title.addEventListener("click", () => { if (!held) { edit(task); } });
    box.append(title);
    if (task.result && task.done == null) { box.append(el("span", "brought mine", task.result)); }
    if (of) { const name = el("span", "proj"); name.append(dot(task.project), el("span", "mine", of.name)); foot.append(name); }
    if (task.level === "high") { foot.append(el("span", "pchip high", "High")); }
    if (task.failed) { foot.append(el("span", "pchip bad", "Did not work")); }
    foot.append(due(task), el("span", "grow"));
    if (who) { foot.append(faceImage(who)); }
    box.append(foot);
    if (task.done == null && who && !(task.stage === "doing" && works())) {
      const line = el("div", "row");
      if (task.stage === "check") { line.append(smallButton("It is done", () => send("plan-step", task.id + "\ndone"), "small")); }
      line.append(smallButton(task.stage === "check" ? "Again" : "Start", () => send("plan-start", task.id), "small"));
      box.append(line);
    }
    box.addEventListener("pointerdown", (event) => { if (event.button === 0 && !event.target.closest(".row")) { hold(event, task, box); } });
    return box;
  }
  /* A card is carried with the pointer, the same in every window. */
  function hold(event, task, box) {
    const from = [event.clientX, event.clientY], at = box.getBoundingClientRect();
    let flies = null, over = null;
    const move = (now) => {
      if (!flies && Math.hypot(now.clientX - from[0], now.clientY - from[1]) < 6) { return; }
      if (!flies) {
        held = true;
        flies = box.cloneNode(true);
        flies.classList.add("flies");
        flies.style.width = at.width + "px";
        document.body.append(flies);
        box.classList.add("held");
      }
      flies.style.transform = "translate(" + (at.left + now.clientX - from[0]) + "px," + (at.top + now.clientY - from[1]) + "px)";
      const under = document.elementFromPoint(now.clientX, now.clientY), column = under && under.closest(".column");
      if (column !== over) {
        if (over) { over.classList.remove("target"); }
        over = column;
        if (over) { over.classList.add("target"); }
      }
    };
    const end = async (now) => {
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", end);
      removeEventListener("pointercancel", end);
      if (!flies) { return; }
      flies.remove();
      box.classList.remove("held");
      if (over) { over.classList.remove("target"); }
      const to = now.type === "pointerup" && over ? over.dataset.stage : null;
      setTimeout(() => { held = false; }, 0);
      if (to && to !== (task.done == null ? task.stage : "done")) { await send("plan-step", task.id + "\n" + to); }
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", end);
    addEventListener("pointercancel", end);
  }
  function board(body) {
    const columns = el("div", "columns");
    for (const [stage, name] of COLUMNS) {
      const box = el("div", "column"), top = el("div", "cardtop");
      const some = stage === "done" ? got.tasks.filter((task) => fits(task) && task.done != null && task.done > got.today - WEEK).sort((a, b) => b.done - a.done) : sorted(open().filter((task) => fits(task) && task.stage === stage));
      box.dataset.stage = stage;
      top.append(el("h3", "", name), el("span", "pchip", String(some.length)));
      if (stage !== "done") {
        const add = smallButton("", () => edit({ stage, project }), "icon plain");
        add.title = "New task";
        add.setAttribute("aria-label", "New task");
        add.append(icon(PLUS));
        top.append(add);
      }
      box.append(top, ...some.map(card));
      columns.append(box);
    }
    body.append(columns);
  }

  /* List */
  function list(body) {
    const box = el("div", "plancard"), now = sorted(open().filter(fits)), far = got.today + WEEK;
    const groups = [["Overdue", now.filter(late)], ["Today", now.filter((task) => task.day === got.today)], ["This week", now.filter((task) => task.day > got.today && task.day <= far)], ["Later", now.filter((task) => task.day > far)], ["No day", now.filter((task) => task.day == null)], ["Done", got.tasks.filter((task) => fits(task) && task.done != null).sort((a, b) => b.done - a.done).slice(0, 30)]];
    for (const [name, some] of groups) { if (some.length) { box.append(el("div", "pgroup", name), ...some.map(row)); } }
    if (!box.children.length) { nothing(box, "Nothing is planned. Add a task, or ask any helper to plan something."); }
    body.append(box);
  }

  /* One task, on the whole page. */
  function field(name, input) { const box = el("label", "", name); box.append(input); return box; }
  function dayInput(day) {
    const input = el("input");
    input.type = "date";
    if (day != null) { input.value = new Date(day * DAY).toISOString().slice(0, 10); }
    return input;
  }
  const dayNumber = (text) => text ? Math.round(Date.parse(text + "T00:00:00Z") / DAY) : null;
  function edit(task) {
    editing = task;
    const form = el("form", "planform"), what = el("input", "title"), note = el("textarea"), day = dayInput(task.day), at = el("input"), into = el("select"), who = el("div", "whopick");
    let chosen = task.who || "", level = task.level || "";
    what.value = task.what || "";
    what.placeholder = "What is to be done?";
    what.setAttribute("aria-label", "What is to be done?");
    what.maxLength = 200;
    note.value = task.note || "";
    note.placeholder = "Links, details, what it should look like";
    at.type = "time";
    at.value = timeText(task.at);
    into.append(new Option(inOwn("No project"), ""), ...got.projects.map((one) => new Option(one.name, one.id)));
    into.value = projectOf(task.project) ? task.project : "";
    const start = smallButton("", () => save(true)), names = () => {
      const one = person(chosen);
      start.hidden = !one;
      if (one) { start.replaceChildren(el("span", "", "Save and start"), " · ", el("span", "mine", one.name)); }
      for (const button of who.children) { button.setAttribute("aria-pressed", button.dataset.who === chosen ? "true" : "false"); }
    };
    for (const one of [{ id: "", name: "Me" }, ...got.people]) {
      const button = el("button");
      button.type = "button";
      button.dataset.who = one.id;
      button.append(one.id ? faceImage(one) : el("span", "you", "•"), el("span", one.id ? "mine" : "", one.name));
      button.addEventListener("click", () => { chosen = one.id; names(); });
      who.append(button);
    }
    names();
    async function save(begin) {
      const body = { id: task.id || "", what: what.value, note: note.value, day: dayNumber(day.value), at: timeNumber(at.value), who: chosen, project: into.value, level, stage: task.stage || "todo", start: begin };
      if (await post("plan-save", JSON.stringify(body))) { close(); }
    }
    const top = el("div", "plantop"), foot = el("div", "row wrap"), grid = el("div", "formgrid"), people = el("div", "field", "Who does it");
    top.append(smallButton("‹ " + inOwn("Back"), close), el("h2", "grow", task.id ? "Task" : "New task"));
    people.append(who);
    const levels = el("div", "field", "Priority");
    levels.append(pressSeg("Priority", [["low", "Low"], ["", "Normal"], ["high", "High"]], level, (to) => { level = to; }));
    grid.append(field("Deadline", day), field("Time", at), field("Project", into), levels);
    const keep = el("button", "main", "Save");
    keep.type = "submit";
    foot.append(keep, start, el("span", "grow"));
    if (task.id) { foot.append(sureButton("Delete", async () => { if (await post("task-forget", task.id)) { close(); } })); }
    form.append(what, people, grid, field("Notes", note));
    if (task.by) { const said = el("p", "quiet small"); said.append(el("span", "", "Written down by"), " ", el("span", "mine", task.by)); form.append(said); }
    if (task.result) {
      const box = el("div", "plancard");
      box.append(el("h3", "", task.failed ? "Why it did not work" : "What came out"), el("div", "brought whole mine", task.result));
      form.append(box);
    }
    form.append(el("p", "quiet small", "A helper works in its own Chrome window and never uses your mouse. What others would see waits for your click."), foot);
    form.addEventListener("submit", (event) => { event.preventDefault(); save(false); });
    show(top, form);
    what.focus();
  }
  function editProject(one) {
    editing = one;
    const form = el("form", "planform"), name = el("input", "title"), day = dayInput(one.day), top = el("div", "plantop"), foot = el("div", "row wrap"), keep = el("button", "main", "Save");
    name.value = one.name || "";
    name.placeholder = "Name of the project";
    name.setAttribute("aria-label", "Name of the project");
    name.maxLength = 60;
    keep.type = "submit";
    top.append(smallButton("‹ " + inOwn("Back"), close), el("h2", "grow", one.id ? "Project" : "New project"));
    foot.append(keep);
    if (one.id) {
      foot.append(smallButton("Open its board", () => { project = one.id; tab = "board"; close(); }), el("span", "grow"), sureButton("Delete", async () => { if (await post("plan-project-forget", one.id)) { project = ""; close(); } }));
    }
    form.append(name, field("Deadline", day), foot);
    if (one.id) { form.append(el("p", "quiet small", "When a project is deleted, its tasks stay.")); }
    form.addEventListener("submit", async (event) => {
      event.preventDefault();
      if (await post("plan-project", JSON.stringify({ id: one.id || "", name: name.value, day: dayNumber(day.value) }))) { close(); }
    });
    show(top, form);
    name.focus();
  }
  function show(top, form) {
    $("planhead").replaceChildren(top);
    $("planbody").className = "";
    $("planbody").replaceChildren(form);
    $("planbody").hidden = false;
    $("everyday").hidden = true;
    waitsShown();
  }
  function close() { editing = null; draw(); load(true); }

  function draw() {
    if (!got || editing) { return; }
    head();
    const body = $("planbody");
    body.replaceChildren();
    body.className = tab === "board" ? "board" : "";
    body.hidden = tab === "every";
    $("everyday").hidden = tab !== "every";
    if (tab === "overview") { overview(body); }
    if (tab === "board") { board(body); }
    if (tab === "list") { list(body); }
    waitsShown();
  }
  async function load(always) {
    const mine = ++asked, now = await get("planner");
    if (!now || mine !== asked) { return; }
    const words = JSON.stringify([now.today, now.tasks, now.projects, now.people, state]);
    // What a helper adds shows by itself, but never under the user's hand.
    if (!always && words === last || held) { return; }
    const typing = document.activeElement && document.activeElement.id === "newtaskwords" && document.activeElement.value;
    if (typing && !always) { return; }
    last = words;
    got = now;
    draw();
  }
  function enter() {
    editing = null;
    load(true);
    clearInterval(timer);
    timer = setInterval(() => { if (place !== "day") { clearInterval(timer); return; } load(false); }, 3000);
  }
  return { open: enter, first: () => tab === "overview" && !editing };
})();
