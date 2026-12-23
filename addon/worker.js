// Mikuda's hands in Chrome. It works only in Mikuda's own window, and only
// on the short list of things in DO. It takes no scripts and no commands.
// See docs/describe/background.md and docs/describe/safety.md, 12e.
"use strict";

const HOST = "com.mikuda.background";
const LOAD_AT_MOST = 12000;
const ANSWER_AT_MOST = 8000;
const nap = (ms) => new Promise((done) => setTimeout(done, ms));
const web = (url) => /^https?:\/\//i.test(url || "");

/* The line to Mikuda. Chrome lets no other add-on use it. */

let port = null;

function connect() {
  if (port) { return; }
  const line = chrome.runtime.connectNative(HOST);
  port = line;
  line.onMessage.addListener((asked) => hear(asked));
  line.onDisconnect.addListener(() => {
    void chrome.runtime.lastError;
    if (port === line) { port = null; }
    // Mikuda is gone: let go at once, and try again by the alarm.
    for (let lane = 0; lane < LANES; lane += 1) { over(lane); }
  });
  line.postMessage({ hello: chrome.runtime.getManifest().version });
}

function tell(message) {
  try { if (port) { port.postMessage(message); } } catch { port = null; }
}

// Chrome wakes this when it starts, and twice a minute while there is no line.
chrome.runtime.onStartup.addListener(connect);
chrome.runtime.onInstalled.addListener(connect);
chrome.alarms.onAlarm.addListener(connect);
chrome.alarms.create("line", { periodInMinutes: 0.5 });
connect();

/* Mikuda's own windows, one tab in each: lane 0 is its usual one, the others
   are for helpers that work side by side. Kept while Chrome runs. */

const LANES = 4;
const owns = Array(LANES).fill(null);
const kept = chrome.storage.session.get("owns").then((got) => {
  (got.owns || []).slice(0, LANES).forEach((one, lane) => { owns[lane] = owns[lane] || one; });
});

function keep(lane, now) {
  owns[lane] = now;
  return chrome.storage.session.set({ owns });
}
const laneOf = (test) => owns.findIndex((own) => own && test(own));

/** The tab of this lane, only if it is still ours in its own window. */
async function mine(lane) {
  await kept;
  const own = owns[lane];
  if (!own) { return null; }
  const tab = await chrome.tabs.get(own.tab).catch(() => null);
  if (!tab || tab.windowId !== own.window) { await keep(lane, null); return null; }
  return tab;
}

/* One piece of work at a time in each lane, known by its number. */

const works = Array(LANES).fill(null); // { number, lane, attached, frame, said }
const alive = (work) => works[work.lane] === work;

function news(lane, what) {
  if (works[lane]) { tell({ news: what, work: works[lane].number }); }
}

let letGo = 0; // when the last page was let go of

async function over(lane) {
  const was = works[lane];
  works[lane] = null;
  if (was && was.attached) { letGo = Date.now(); await chrome.debugger.detach({ tabId: was.attached }).catch(() => {}); }
}

/** The user has it, or it is gone. */
function lost(lane) {
  if (lane < 0) { return; }
  news(lane, "closed");
  over(lane);
  keep(lane, null);
}

chrome.windows.onFocusChanged.addListener((id) => {
  const lane = laneOf((own) => own.window === id);
  if (lane >= 0) { news(lane, "front"); }
});
chrome.windows.onRemoved.addListener((id) => lost(laneOf((own) => own.window === id)));
chrome.tabs.onRemoved.addListener((id) => lost(laneOf((own) => own.tab === id)));
// The user opened another tab in this window: it is theirs now.
chrome.tabs.onActivated.addListener(({ tabId, windowId }) => {
  const lane = laneOf((own) => own.window === windowId);
  if (lane >= 0 && tabId !== owns[lane].tab) { news(lane, "front"); }
});
// A page opened a tab or window of its own: go there in our tab instead.
chrome.tabs.onCreated.addListener(async (tab) => {
  const lane = laneOf((own) => own.tab === tab.openerTabId);
  if (lane < 0 || !works[lane]) { return; }
  const address = tab.pendingUrl || tab.url;
  await chrome.tabs.remove(tab.id).catch(() => {});
  if (works[lane] && owns[lane] && web(address)) { chrome.tabs.update(owns[lane].tab, { url: address }).catch(() => {}); }
});

const workOn = (tab) => works.find((work) => work && work.attached && work.attached === tab);

chrome.debugger.onDetach.addListener((from, why) => {
  const work = workOn(from.tabId);
  if (!work) { return; }
  work.attached = null;
  news(work.lane, why === "canceled_by_user" ? "cancelled" : "closed");
  over(work.lane);
});

chrome.debugger.onEvent.addListener((from, what, parts) => {
  const work = workOn(from.tabId);
  if (!work) { return; }
  const said = (kind, words) => {
    work.said.push({ kind: String(kind).slice(0, 20), words: String(words || "").slice(0, 300) });
    work.said = work.said.slice(-5);
  };
  // On the way to another page, from the click until the page comes.
  if (parts && parts.frameId === work.frame) {
    if (what === "Page.frameRequestedNavigation") { work.going = true; }
    if (what === "Page.frameStoppedLoading") { work.going = false; }
  }
  if (what === "Page.frameNavigated" && parts.frame.id === work.frame) { work.going = false; }
  if (what === "Runtime.bindingCalled" && parts.name === "mikudaHeard") {
    try { const one = JSON.parse(parts.payload); said(one.kind, one.words); } catch {}
  }
  if (what === "Page.javascriptDialogOpening") {
    // One that TAME did not catch. A plain message is closed. A question is
    // answered "no": only the user may say yes, and they cannot see it here.
    const plain = parts.type === "alert";
    said(parts.type, parts.message);
    chrome.debugger.sendCommand(from, "Page.handleJavaScriptDialog", { accept: plain }).catch(() => {});
  }
  if (what === "Fetch.requestPaused") {
    const file = isFile(parts);
    if (file) { said("download", ""); }
    chrome.debugger.sendCommand(from, file ? "Fetch.failRequest" : "Fetch.continueRequest",
      file ? { requestId: parts.requestId, errorReason: "Aborted" } : { requestId: parts.requestId }).catch(() => {});
  }
});

/** Whether Chrome would save this answer as a file instead of showing it. */
function isFile({ responseHeaders, responseStatusCode }) {
  if (!responseHeaders || (responseStatusCode >= 300 && responseStatusCode < 400)) { return false; }
  const get = (name) => (responseHeaders.find((one) => one.name.toLowerCase() === name) || { value: "" }).value.toLowerCase();
  if (get("content-disposition").trim().startsWith("attachment")) { return true; }
  const kind = get("content-type").split(";")[0].trim();
  return !!kind && !/^(text|image|audio|video|multipart)\/|[/+](html|xml|json|pdf|javascript)$/.test(kind);
}

/** One call to Chrome's own tools, for the tab of this work only. */
function tool(work, method, parts) {
  if (!alive(work) || !work.attached) { throw new Error("over"); }
  return Promise.race([
    chrome.debugger.sendCommand({ tabId: work.attached }, method, parts || {}).catch((error) => {
      // Chrome wraps its reason in JSON.
      let why = String((error && error.message) || error);
      try { why = JSON.parse(why).message || why; } catch {}
      throw new Error(why);
    }),
    nap(ANSWER_AT_MOST).then(() => { throw new Error("silent"); }),
  ]);
}

/**
 * Runs in the page before its own scripts. New windows open here instead,
 * messages never pop up over the user's work, and nothing reaches the
 * user's clipboard or printer.
 */
const TAME = `(() => {
  const heard = window.mikudaHeard;
  delete window.mikudaHeard;
  const said = (kind, words) => { try { heard(JSON.stringify({ kind, words: String(words === undefined ? "" : words).slice(0, 300) })); } catch {} };
  if (heard) {
    window.alert = (words) => said("alert", words);
    window.confirm = (words) => { said("confirm", words); return false; };
    window.prompt = (words) => { said("prompt", words); return null; };
  }
  const go = (to) => {
    try { if (to) { (window.top || window).location.href = new URL(to, location.href).href; } } catch {}
    return null;
  };
  window.open = (to) => go(to);
  window.print = () => {};
  const here = (event) => {
    const path = event.composedPath ? event.composedPath() : [];
    for (const one of path) {
      if (one && one.tagName === "A" && one.hasAttribute("download")) { event.preventDefault(); }
      if (one && one.target && one.tagName && /^(A|AREA|FORM)$/.test(one.tagName)) { one.target = "_top"; }
    }
  };
  addEventListener("click", here, true);
  addEventListener("submit", here, true);
  const press = HTMLElement.prototype.click;
  HTMLAnchorElement.prototype.click = function () {
    if (!this.hasAttribute("download")) { if (this.target) { this.target = "_top"; } press.call(this); }
  };
  const no = () => Promise.reject(new DOMException("Not allowed", "NotAllowedError"));
  const board = navigator.clipboard && Object.getPrototypeOf(navigator.clipboard);
  if (board) { for (const name of ["write", "writeText", "read", "readText"]) { try { board[name] = no; } catch {} } }
  const run = Document.prototype.execCommand;
  Document.prototype.execCommand = function (what, ...rest) {
    return /^(copy|cut|paste)$/i.test(String(what)) ? false : run.call(this, what, ...rest);
  };
})()`;

async function attach(work, tab) {
  if (work.attached === tab) { return; }
  const alone = !works.some((one) => one && one.attached);
  await chrome.debugger.attach({ tabId: tab }, "1.3");
  if (!alive(work)) { await chrome.debugger.detach({ tabId: tab }).catch(() => {}); throw new Error("over"); }
  work.attached = tab;
  // Chrome's bar stays for a while after the last work.
  if (alone && Date.now() - letGo > 4000) {
    work.bar = { since: Date.now(), height: (await chrome.tabs.get(tab)).height };
  }
  await tool(work, "Page.enable");
  work.frame = (await tool(work, "Page.getFrameTree")).frameTree.frame.id;
  await tool(work, "Runtime.enable");
  await tool(work, "Runtime.addBinding", { name: "mikudaHeard" });
  await tool(work, "Page.addScriptToEvaluateOnNewDocument", { source: TAME });
  await tool(work, "Runtime.evaluate", { expression: TAME }).catch(() => {});
  // No downloads, no file pickers, and the page believes it is in front.
  await tool(work, "Fetch.enable", { patterns: [{ resourceType: "Document", requestStage: "Response" }] });
  await tool(work, "Page.setInterceptFileChooserDialog", { enabled: true });
  await tool(work, "Emulation.setFocusEmulationEnabled", { enabled: true });
}

/** Chrome's own bar slides in when the work begins, and moves the page. */
async function bar(work) {
  while (alive(work) && work.bar) {
    const tab = await chrome.tabs.get(work.attached).catch(() => null);
    if (!tab || tab.height !== work.bar.height || Date.now() - work.bar.since > 600) { work.bar = null; }
    await nap(40);
  }
}

/** Wait until the page is loaded and has had a moment to draw. */
async function settle(work, first) {
  await nap(first);
  const until = Date.now() + LOAD_AT_MOST;
  while (Date.now() < until) {
    const own = owns[work.lane];
    const tab = own && await chrome.tabs.get(own.tab).catch(() => null);
    if (!tab || (tab.status === "complete" && !(alive(work) && work.going))) { break; }
    await nap(50);
  }
  await bar(work);
  await nap(80);
}

/** The tab of this work, ready to be used. Says why when it is not. */
async function page(work) {
  const tab = await mine(work.lane);
  if (!tab) { throw new Error("none"); }
  if (!tab.active) { throw new Error("other tab"); }
  if (!web(tab.url)) { throw new Error("not web"); }
  await attach(work, tab.id);
  await bar(work);
  return tab;
}

/** A place apart from the page's own scripts, so they cannot fool us. */
async function apart(work, expression) {
  const { frameTree } = await tool(work, "Page.getFrameTree");
  const { executionContextId } = await tool(work, "Page.createIsolatedWorld", { frameId: frameTree.frame.id, worldName: "mikuda" });
  const { result, exceptionDetails } = await tool(work, "Runtime.evaluate", { expression, contextId: executionContextId });
  if (exceptionDetails) { throw new Error("unreadable"); }
  return result;
}

const KINDS = {
  button: "button", link: "link", textbox: "field", searchbox: "field", spinbutton: "field",
  textboxwithcombobox: "field", combobox: "list", comboboxmenubutton: "list", comboboxselect: "list",
  listbox: "list", checkbox: "checkbox", radio: "choice", radiobutton: "choice", switch: "checkbox",
  tab: "tab", menuitem: "menu item", menuitemcheckbox: "menu item", menuitemradio: "menu item",
  menulistoption: "item", option: "item", treeitem: "item", slider: "slider", togglebutton: "button",
  popupbutton: "button", disclosuretriangle: "button", heading: "heading", image: "image", img: "image",
  statictext: "text",
};
const QUIET = new Set(["heading", "image", "text"]);
const kindOf = (node) => (node.ignored ? null : KINDS[String(node.role && node.role.value).toLowerCase()] || null);
const nameOf = (node) => String((node.name && node.name.value) || "").replace(/\s+/g, " ").trim().slice(0, 300);
const addressOf = (node) => {
  const found = (node.properties || []).find((one) => one.name === "url");
  return found ? String(found.value.value || "").slice(0, 600) : undefined;
};

/** What can be seen and used in the page now. Never what a field holds. */
async function list(work, width, height) {
  const [{ nodes }, shot] = await Promise.all([
    tool(work, "Accessibility.getFullAXTree"),
    tool(work, "DOMSnapshot.captureSnapshot", { computedStyles: [] }),
  ]);
  const main = shot.documents[0];
  const places = new Map();
  main.layout.nodeIndex.forEach((node, at) => {
    const id = main.nodes.backendNodeId[node];
    if (!places.has(id)) { places.set(id, main.layout.bounds[at]); }
  });
  const across = main.scrollOffsetX || 0, down = main.scrollOffsetY || 0;
  const all = new Map(nodes.map((node) => [node.nodeId, node]));
  const things = [];
  const visit = (id, inside) => {
    const node = all.get(id);
    if (!node || things.length >= 600) { return; }
    const kind = kindOf(node), name = nameOf(node), box = places.get(node.backendDOMNodeId);
    if (kind && (name || kind === "field") && box && !(kind === "text" && inside)) {
      const [x, y, w, h] = [box[0] - across, box[1] - down, box[2], box[3]].map(Math.round);
      const [cx, cy] = [x + w / 2, y + h / 2];
      if (w > 0 && h > 0 && cx >= 0 && cy >= 0 && cx < width && cy < height) {
        things.push({ kind, name, address: kind === "link" ? addressOf(node) : undefined, x, y, w, h });
      }
    }
    // What is inside a field is what the user wrote: never read.
    if (kind === "field") { return; }
    const within = inside || (kind && !QUIET.has(kind)) || (kind === "heading" && !!name);
    for (const child of node.childIds || []) { visit(child, within); }
  };
  const root = nodes.find((node) => !node.parentId) || nodes[0];
  if (root) { visit(root.nodeId, false); }
  return things;
}

async function sizes(work) {
  const { cssLayoutViewport: view } = await tool(work, "Page.getLayoutMetrics");
  return { width: view.clientWidth, height: view.clientHeight };
}

const DEEPEST = `let e = START; while (e && e.shadowRoot && e.shadowRoot.NEXT) { const n = e.shadowRoot.NEXT; if (n === e) break; e = n; } return e;`;
const under = (x, y) => `(() => { ${DEEPEST.replace("START", `document.elementFromPoint(${x}, ${y})`).replaceAll("NEXT", `elementFromPoint(${x}, ${y})`)} })()`;
const FOCUSED = `(() => { ${DEEPEST.replace("START", "document.activeElement").replaceAll("NEXT", "activeElement")} })()`;

const READ = `JSON.stringify((() => {
  const main = document.querySelector("main, article, [role=main]");
  const all = document.body ? document.body.innerText : "";
  const own = main ? main.innerText : "";
  const results = [...document.querySelectorAll('a[data-testid="result-title-a"]')];
  return {
    words: (own.length > 600 ? own : all).slice(0, 30000),
    results: results.slice(0, 20).map((a) => a.href),
  };
})())`;

/** Real facts about one element, read apart from the page. */
const FACTS = `function () {
  const e = this, tag = (e.tagName || "").toLowerCase();
  const kind = (e.getAttribute("type") || "").toLowerCase();
  const typed = tag === "textarea" || e.isContentEditable || (tag === "input" && !/^(button|submit|reset|checkbox|radio|file|image|range|color|hidden)$/.test(kind));
  const labels = [...(e.labels || [])].map((l) => l.innerText);
  const own = ["autocomplete", "name", "id", "placeholder", "aria-label", "title"].map((a) => a + "=" + (e.getAttribute(a) || ""));
  return {
    frame: /^(iframe|frame|object|embed|fencedframe)$/.test(tag), field: typed, file: tag === "input" && kind === "file",
    top: e === document.body || e === document.documentElement,
    hints: ["type=" + kind, ...own, "label=" + labels.join(" ")].join("; ").replace(/\\s+/g, " ").slice(0, 600),
    text: typed ? "" : (e.innerText || "").replace(/\\s+/g, " ").trim().slice(0, 301),
  };
}`;

/** The real names of one element: its own, and the button or link it is in. */
async function about(work, found) {
  if (!found || !found.objectId) { return null; }
  const { result } = await tool(work, "Runtime.callFunctionOn", { objectId: found.objectId, functionDeclaration: FACTS, returnByValue: true });
  const facts = result.value;
  if (!facts) { return null; }
  const { nodes } = await tool(work, "Accessibility.getPartialAXTree", { objectId: found.objectId, fetchRelatives: true });
  const all = new Map(nodes.map((node) => [node.nodeId, node]));
  const names = [];
  const add = (name) => { if (name && !names.includes(name)) { names.push(name); } };
  let kind = null, address;
  for (let node = nodes[0], steps = 0; node && steps < 60; node = all.get(node.parentId), steps += 1) {
    const now = kindOf(node);
    if (!now) { continue; }
    if (QUIET.has(now)) { add(nameOf(node)); continue; }
    kind = now;
    address = addressOf(node);
    const name = nameOf(node);
    if (name) { names.unshift(...(names.includes(name) ? [] : [name])); }
    break;
  }
  // A thing the page gave no name counts by its own words, if they are few.
  if (facts.text && facts.text.length <= 200) { add(facts.text); }
  return { names, kind, address, frame: facts.frame, field: facts.field, file: facts.file, top: facts.top, hints: facts.hints };
}

const at = async (work, x, y) => about(work, await apart(work, under(Number(x), Number(y))));
const focus = async (work) => about(work, await apart(work, FOCUSED));
// Mikuda sends the fields back in another order.
const flat = (one) => JSON.stringify(Object.entries(JSON.parse(JSON.stringify(one || {}))).sort());
const same = (a, b) => flat(a) === flat(b);

async function mouse(work, type, x, y, rest) {
  await tool(work, "Input.dispatchMouseEvent", { type, x, y, button: "none", ...rest });
}

const KEYS = {
  Enter: ["Enter", 13, "\r"], Tab: ["Tab", 9], Escape: ["Escape", 27], Backspace: ["Backspace", 8], Delete: ["Delete", 46],
  Home: ["Home", 36], End: ["End", 35], PageUp: ["PageUp", 33], PageDown: ["PageDown", 34],
  ArrowUp: ["ArrowUp", 38], ArrowDown: ["ArrowDown", 40], ArrowLeft: ["ArrowLeft", 37], ArrowRight: ["ArrowRight", 39], " ": ["Space", 32, " "],
};

/* Everything Mikuda can ask for. Anything else is refused. */
const DO = {
  async begin(asked, _, lane) {
    await over(lane);
    works[lane] = { number: asked.work, lane, attached: null, said: [] };
    const tab = await mine(lane);
    if (!tab) { return { open: false, front: false }; }
    // With another tab in front there, the user has taken the window.
    if (!tab.active) { await keep(lane, null); return { open: false, front: false }; }
    const { focused } = await chrome.windows.get(owns[lane].window);
    return { open: web(tab.url), front: focused };
  },
  async open({ url }, work) {
    if (!web(url)) { throw new Error("not web"); }
    let tab = await mine(work.lane);
    if (tab && !tab.active) { throw new Error("other tab"); }
    if (!tab) {
      // Never in front. An empty page first, so ours is ready before the site.
      const made = await chrome.windows.create({ url: "about:blank", focused: false, width: 1280, height: 900, left: 60 + 40 * work.lane, top: 60 + 40 * work.lane });
      tab = made.tabs[0];
      await keep(work.lane, { window: made.id, tab: tab.id });
    }
    await attach(work, tab.id);
    const { errorText } = await tool(work, "Page.navigate", { url }).catch((error) => { if (error.message === "silent") { return {}; } throw error; });
    if (errorText && errorText !== "net::ERR_ABORTED") { throw new Error("not opened: " + errorText); }
    await settle(work, 150);
    return {};
  },
  async see({ longest, things }, work) {
    const tab = await page(work);
    const { width, height } = await sizes(work);
    const seen = { url: tab.url, title: tab.title || "", width, height, said: work.said };
    if (longest) {
      const { pageX, pageY } = (await tool(work, "Page.getLayoutMetrics")).cssVisualViewport;
      const scale = Math.min(1, longest / Math.max(width, height));
      const { data } = await tool(work, "Page.captureScreenshot", { format: "jpeg", quality: 85, clip: { x: pageX, y: pageY, width, height, scale } });
      seen.picture = data;
    }
    if (things) { seen.things = await list(work, width, height); }
    work.said = [];
    return seen;
  },
  // For research: the words that can be read, never what a field holds.
  async read(_, work) {
    const tab = await page(work);
    const { value } = await apart(work, READ);
    return { url: tab.url, title: tab.title || "", ...JSON.parse(value) };
  },
  // For Confirm: every pixel as it is.
  async exact(_, work) {
    const tab = await page(work);
    return { url: tab.url, picture: (await tool(work, "Page.captureScreenshot", { format: "png" })).data };
  },
  async at({ x, y }, work) {
    const tab = await page(work);
    return { url: tab.url, found: await at(work, x, y) };
  },
  async focus(_, work) {
    const tab = await page(work);
    return { url: tab.url, found: await focus(work) };
  },
  async hover({ x, y }, work) {
    await page(work);
    await mouse(work, "mouseMoved", x, y);
    await settle(work, 150);
    return {};
  },
  async click({ x, y, button, times, url, found }, work) {
    const tab = await page(work);
    // Read again just before: it must be what was checked.
    if (tab.url !== url || !same(await at(work, x, y), found)) { throw new Error("changed"); }
    await mouse(work, "mouseMoved", x, y);
    for (let count = 1; count <= times; count += 1) {
      await mouse(work, "mousePressed", x, y, { button, clickCount: count });
      await mouse(work, "mouseReleased", x, y, { button, clickCount: count });
    }
    await settle(work, 150);
    return {};
  },
  async type({ text, url, found }, work) {
    const tab = await page(work);
    if (tab.url !== url || !same(await focus(work), found)) { throw new Error("changed"); }
    await tool(work, "Input.insertText", { text });
    await settle(work, 120);
    return {};
  },
  async key({ key, modifiers, url, found }, work) {
    const tab = await page(work);
    if (tab.url !== url || !same(await focus(work), found)) { throw new Error("changed"); }
    const letter = /^[a-z0-9]$/.test(key);
    if (!letter && !KEYS[key]) { throw new Error("unknown"); }
    const [code, number, words] = letter
      ? [(/\d/.test(key) ? "Digit" : "Key") + key.toUpperCase(), key.toUpperCase().charCodeAt(0), key]
      : KEYS[key];
    const shown = letter && modifiers === 8 ? key.toUpperCase() : key;
    const typed = modifiers & ~8 ? undefined : letter ? shown : words;
    const parts = { key: shown, code, windowsVirtualKeyCode: number, modifiers };
    await tool(work, "Input.dispatchKeyEvent", { type: typed ? "keyDown" : "rawKeyDown", text: typed, unmodifiedText: typed, ...parts });
    await tool(work, "Input.dispatchKeyEvent", { type: "keyUp", ...parts });
    await settle(work, 150);
    return {};
  },
  async scroll({ x, y, steps }, work) {
    await page(work);
    await mouse(work, "mouseWheel", x, y, { deltaX: 0, deltaY: -steps * 100 });
    await settle(work, 250);
    return {};
  },
  async history({ by }, work) {
    await page(work);
    const { currentIndex, entries } = await tool(work, "Page.getNavigationHistory");
    const entry = entries[currentIndex + (by < 0 ? -1 : 1)];
    if (!entry || !web(entry.url)) { throw new Error("no page"); }
    await tool(work, "Page.navigateToHistoryEntry", { entryId: entry.id }).catch(() => {});
    await settle(work, 200);
    return {};
  },
  async reload(_, work) {
    await page(work);
    await tool(work, "Page.reload").catch(() => {});
    await settle(work, 200);
    return {};
  },
};

/* One thing after the other in each lane. The end never waits for the rest. */
const queues = Array(LANES).fill(Promise.resolve());

function hear(asked) {
  if (asked.do === "end") {
    const lane = works.findIndex((work) => work && work.number === asked.work);
    if (lane >= 0) { over(lane); }
    return;
  }
  // Mikuda has newer files for this add-on.
  if (asked.do === "renew") { chrome.runtime.reload(); return; }
  const lane = asked.do === "begin" ? Number(asked.lane) || 0 : works.findIndex((work) => work && work.number === asked.work);
  if (lane >= LANES) { tell({ number: asked.number, no: "unknown" }); return; }
  // Work that is over is told so in the first queue.
  const line = Math.max(lane, 0);
  queues[line] = queues[line].then(async () => {
    const answer = { number: asked.number };
    try {
      const work = works[line];
      if (!Object.hasOwn(DO, asked.do)) { throw new Error("unknown"); }
      if (asked.do !== "begin" && (!work || work.number !== asked.work)) { throw new Error("over"); }
      answer.ok = await DO[asked.do](asked, work, line);
    } catch (error) {
      answer.no = String((error && error.message) || error).slice(0, 200);
    }
    tell(answer);
  });
}
