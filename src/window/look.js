/* Looking back and ahead: how much AI was used, the days, and the files made. */
const lookPage = (() => {
  const DAY = 86400000;
  let used = null, days = null, files = null, span = 30, what = "tokens", month = null, picked = null, kind = "";
  const bangla = () => document.documentElement.lang === "bn";
  const date = (day, how) => new Intl.DateTimeFormat(bangla() ? "bn-BD" : "en-GB", { timeZone: "UTC", ...how }).format(day * DAY);
  const number = (many) => new Intl.NumberFormat(bangla() ? "bn-BD" : "en-GB", { notation: many >= 10000 ? "compact" : "standard", maximumFractionDigits: 1 }).format(many);
  const whole = (many) => new Intl.NumberFormat(bangla() ? "bn-BD" : "en-GB").format(many);
  const clock = (at) => String(Math.floor(at / 60)).padStart(2, "0") + ":" + String(at % 60).padStart(2, "0");
  function long(seconds) {
    const unit = (many, name) => new Intl.NumberFormat(bangla() ? "bn-BD" : "en-GB", { style: "unit", unit: name, unitDisplay: "short" }).format(many);
    if (seconds < 60) { return unit(Math.round(seconds), "second"); }
    const minutes = Math.round(seconds / 60);
    return minutes < 60 ? unit(minutes, "minute") : unit(Math.floor(minutes / 60), "hour") + " " + unit(minutes % 60, "minute");
  }
  const FREE = ["instant", "direct", "saved steps", "settings", "fun", "memory"];
  const NAMES = { "claude-code": "Claude Code", "claude-code quick": "Claude Code, quick", codex: "Codex", claude: "Claude API", team: "Helpers", instant: "With no AI", direct: "With no AI", "saved steps": "With no AI", settings: "With no AI", fun: "With no AI", memory: "With no AI" };
  const add = (rows) => rows.reduce((sum, row) => { for (const one of ["tasks", "replies", "read", "written", "seconds"]) { sum[one] += row[one]; } return sum; }, { tasks: 0, replies: 0, read: 0, written: 0, seconds: 0 });
  const tokens = (sum) => sum.read + sum.written;
  function seg(label, all, now, then) {
    const box = el("div", "seg");
    box.setAttribute("role", "group");
    box.setAttribute("aria-label", label);
    for (const [value, words] of all) {
      const button = el("button", "", words);
      button.type = "button";
      button.setAttribute("aria-pressed", value === now ? "true" : "false");
      button.addEventListener("click", () => then(value));
      box.append(button);
    }
    return box;
  }
  function head(title, ...rest) {
    const row = el("div", "lookhead");
    row.append(el("h2", "grow", title), ...rest);
    return row;
  }

  /* Usage */
  function drawUsed() {
    const body = $("usagebody"), rows = used.rows.filter((row) => !span || row.day > used.today - span);
    body.replaceChildren(head("Usage", seg("Days", [[7, "7 days"], [30, "30 days"], [0, "All"]], span, (value) => { span = value; drawUsed(); })));
    if (!rows.length) { empty(body, "Nothing yet. Each request to Mikuda is counted here."); return; }
    const sum = add(rows), free = add(rows.filter((row) => FREE.includes(row.brain)));
    const tiles = el("div", "tiles");
    for (const [name, value, small] of [["Requests", whole(sum.tasks), ""], ["With no AI", whole(free.tasks), ""], ["AI answers", whole(sum.replies), ""], ["Tokens", number(tokens(sum)), whole(tokens(sum))]]) {
      const one = el("div", "stat");
      one.append(el("span", "quiet small", name), el("b", "", value));
      if (small) { one.title = small; }
      tiles.append(one);
    }
    body.append(tiles, chart(rows), table(rows));
    body.append(el("p", "quiet small", "Tokens are what the AI read and wrote, as its service counted them. Not every AI says it. The numbers are the same as in task-times.csv, in Mikuda's folder on this computer."));
  }
  function chart(rows) {
    const first = span ? used.today - span + 1 : Math.max(Math.min(...rows.map((row) => row.day)), used.today - 89);
    const by = new Map();
    for (const row of rows) { by.set(row.day, [...(by.get(row.day) || []), row]); }
    const value = (day) => { const sum = add(by.get(day) || []); return what === "tokens" ? tokens(sum) : sum.tasks; };
    const all = [];
    for (let day = first; day <= used.today; day++) { all.push(day); }
    const most = Math.max(1, ...all.map(value));
    const card = el("div", "chartcard"), top = el("div", "lookhead"), tip = el("span", "quiet small tip"), bars = el("div", "bars");
    const rest = () => { tip.replaceChildren(el("span", "", "Most on one day:"), document.createTextNode(" " + number(most))); };
    top.append(el("h3", "", "Each day"), tip, el("span", "grow"), seg("Show", [["tokens", "Tokens"], ["tasks", "Requests"]], what, (next) => { what = next; drawUsed(); }));
    rest();
    bars.setAttribute("role", "img");
    bars.setAttribute("aria-label", what === "tokens" ? "Tokens each day. The table below has the numbers." : "Requests each day. The table below has the numbers.");
    for (const day of all) {
      const slot = el("span", "slot"), bar = el("i"), many = value(day);
      bar.style.height = many ? Math.max(2, 100 * many / most) + "%" : "0";
      slot.append(bar);
      slot.addEventListener("mouseenter", () => { tip.textContent = date(day, { weekday: "short", day: "numeric", month: "short" }) + ": " + whole(many); });
      slot.addEventListener("mouseleave", rest);
      bars.append(slot);
    }
    const ends = el("div", "ends quiet small");
    ends.append(el("span", "", date(first, { day: "numeric", month: "short" })), el("span", "", "Today"));
    card.append(top, bars, ends);
    return card;
  }
  function table(rows) {
    const by = new Map();
    for (const row of rows) { const name = NAMES[row.brain] || row.brain; by.set(name, [...(by.get(name) || []), row]); }
    const made = el("table", "looktable"), line = el("tr");
    for (const name of ["What answered", "Requests", "AI answers", "Read", "Written", "Time"]) { const cell = el("th", "", name); cell.scope = "col"; line.append(cell); }
    made.append(line);
    for (const [name, some] of [...by].sort((a, b) => add(b[1]).tasks - add(a[1]).tasks)) {
      const sum = add(some), row = el("tr"), first = el("th", "", name);
      first.scope = "row";
      row.append(first, ...[whole(sum.tasks), whole(sum.replies), sum.read ? whole(sum.read) : "–", sum.written ? whole(sum.written) : "–", long(sum.seconds)].map((text) => el("td", "", text)));
      made.append(row);
    }
    const box = el("div", "tablebox");
    box.append(made);
    return box;
  }

  /* Calendar */
  const KINDS = { job: "Mikuda does it", mine: "Your job", reminder: "Reminder", task: "Task", done: "Done" };
  function first(month) { const one = new Date(month * DAY); return Date.UTC(one.getUTCFullYear(), one.getUTCMonth(), 1) / DAY; }
  function drawDays() {
    const body = $("calendarbody"), start = first(month), lead = (start + 3) % 7, now = new Date(start * DAY), next = Date.UTC(now.getUTCFullYear(), now.getUTCMonth() + 1, 1) / DAY;
    const step = (label, sign, to) => { const button = el("button", "small", sign); button.type = "button"; button.title = label; button.setAttribute("aria-label", label); button.addEventListener("click", () => { month = to; picked = null; drawDays(); }); return button; };
    const title = head("");
    title.firstChild.textContent = date(start, { month: "long", year: "numeric" });
    // Only the months it knows.
    const back = step("The month before", "‹", start - 1), on = step("The next month", "›", next);
    back.disabled = start <= days.today - 62;
    on.disabled = next > days.today + 100;
    title.append(back, step("Today", "Today", days.today), on);
    const grid = el("div", "month");
    for (let at = 0; at < 7; at++) { grid.append(el("span", "weekday", date(4 + at, { weekday: "short" }))); }
    for (let at = 0; at < lead; at++) { grid.append(el("span", "blank")); }
    for (let day = start; day < next; day++) {
      const some = days.days.filter((one) => one.day === day), cell = el("button", "date" + (day === days.today ? " today" : "") + (day < days.today ? " over" : ""));
      cell.type = "button";
      cell.setAttribute("aria-pressed", day === picked ? "true" : "false");
      cell.setAttribute("aria-label", date(day, { day: "numeric", month: "long" }) + ", " + some.length);
      cell.append(el("b", "", date(day, { day: "numeric" })));
      for (const one of some.slice(0, some.length > 3 ? 2 : 3)) { cell.append(el("span", "bit k-" + one.kind, (one.at == null ? "" : clock(one.at) + " ") + one.what)); }
      if (some.length > 3) { cell.append(el("span", "bit more", "+" + (some.length - 2))); }
      cell.addEventListener("click", () => { picked = day; drawDays(); });
      grid.append(cell);
    }
    const list = el("div", "agenda"), day = picked == null ? (days.today >= start && days.today < next ? days.today : start) : picked;
    const some = days.days.filter((one) => one.day === day);
    list.append(el("h3", "", date(day, { weekday: "long", day: "numeric", month: "long" })));
    for (const one of some) {
      const row = el("div", "agendarow k-" + one.kind);
      row.append(el("span", "quiet at", one.at == null ? "" : clock(one.at)), el("span", "grow", one.what), el("span", "quiet small", KINDS[one.kind]));
      list.append(row);
    }
    if (!some.length) { list.append(el("p", "quiet small", "Nothing on this day.")); }
    body.replaceChildren(title, grid, list);
  }

  /* Library */
  const SORTS = [["Pictures", ["png", "jpg", "jpeg", "webp", "gif", "svg", "psd", "heic", "tif", "tiff"]], ["Documents", ["txt", "md", "pdf", "doc", "docx", "rtf", "html", "ppt", "pptx"]], ["Tables", ["csv", "tsv", "xls", "xlsx"]], ["Video and sound", ["mp4", "mov", "webm", "mp3", "wav", "m4a", "ogg"]]];
  const sort = (file) => (SORTS.find(([, ends]) => ends.includes(file.end)) || ["Other"])[0];
  function drawFiles() {
    const body = $("librarybody"), find = $("libraryfind").value.trim().toLowerCase(), here = [...new Set(files.map(sort))];
    if (!here.includes(kind)) { kind = ""; }
    const chips = $("librarychips");
    chips.replaceChildren(...(here.length > 1 ? ["", ...here] : []).map((one) => {
      const button = el("button", "", one || "All");
      button.type = "button";
      button.setAttribute("aria-pressed", one === kind ? "true" : "false");
      button.addEventListener("click", () => { kind = one; drawFiles(); });
      return button;
    }));
    const some = files.filter((file) => (!kind || sort(file) === kind) && (!find || (file.name + " " + file.folder + " " + file.request).toLowerCase().includes(find)));
    body.replaceChildren();
    if (!some.length) { empty(body, files.length ? "Nothing here with these words." : "No files yet. What Mikuda makes or changes for you is listed here."); return; }
    for (const file of some) {
      const row = el("div", "filerow"), text = el("div", "grow"), button = el("button", "small", "Show in folder");
      button.type = "button";
      button.addEventListener("click", () => post("library-show", file.id));
      const about = el("span", "sub quiet small");
      about.append(el("span", "", file.folder || ""), document.createTextNode(" · "), el("span", "", date(Math.floor((file.at - new Date(file.at * 1000).getTimezoneOffset() * 60) / 86400), { day: "numeric", month: "short" })), document.createTextNode(" · "), el("span", "", file.request));
      text.append(el("b", "", file.name), about);
      row.append(el("span", "fileend", file.end.slice(0, 4) || "file"), text, button);
      body.append(row);
    }
  }
  $("libraryfind").addEventListener("input", () => { if (files) { drawFiles(); } });

  async function load(name) {
    const got = await get(name);
    if (!got) { return; }
    if (name === "usage") { used = got; drawUsed(); }
    if (name === "calendar") { days = got; month = month == null ? got.today : month; drawDays(); }
    if (name === "library") { files = got.files; drawFiles(); }
  }
  return { load };
})();
