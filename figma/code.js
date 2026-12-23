// Mikuda's own Figma plugin. It asks the Mikuda on this computer for work,
// knows a short list of commands and nothing else, and changes only frames it
// made itself: new ones, or copies of what is selected.
const PORT = 47133;
const CODE = "MIKUDA_CODE";
const MARK = "mikuda";
const THINGS_AT_MOST = 300;

figma.showUI(__html__, { width: 260, height: 96 });
const tell = (state, more) => figma.ui.postMessage({ state, more });
const nap = (time) => new Promise((done) => setTimeout(done, time));

/** The frame of Mikuda's own that this is in, or null. */
function own(node) {
  let root = null;
  for (let at = node; at && at.type !== "PAGE" && at.type !== "DOCUMENT"; at = at.parent) {
    if (at.getPluginData(MARK) === "own") { root = at; }
  }
  return root;
}

const hex = ({ r, g, b }) => "#" + [r, g, b].map((part) => Math.round(part * 255).toString(16).padStart(2, "0")).join("").toUpperCase();
const paint = (text) => ({
  type: "SOLID",
  color: { r: parseInt(text.slice(1, 3), 16) / 255, g: parseInt(text.slice(3, 5), 16) / 255, b: parseInt(text.slice(5, 7), 16) / 255 },
});

/** What is in a frame, in order from back to front. */
function describe(root) {
  const things = [];
  const visit = (node, parent) => {
    if (things.length >= THINGS_AT_MOST) { return; }
    const thing = { id: node.id, in: parent, kind: node.type.toLowerCase(), name: node.name.slice(0, 60) };
    if ("x" in node) { thing.at = [node.x, node.y, node.width, node.height].map(Math.round); }
    if (node.visible === false) { thing.hidden = true; }
    if ("fills" in node && Array.isArray(node.fills) && node.fills[0]) {
      thing.fill = node.fills[0].type === "SOLID" ? hex(node.fills[0].color) : node.fills[0].type.toLowerCase();
    }
    if (node.type === "TEXT") {
      thing.words = node.characters.slice(0, 200);
      if (typeof node.fontSize === "number") { thing.size = node.fontSize; }
    }
    things.push(thing);
    if ("children" in node) { for (const child of node.children) { visit(child, node.id); } }
  };
  visit(root, null);
  return things;
}

const INTER = { family: "Inter", style: "Regular" };
const THICK = { family: "Inter", style: "Bold" };

/** The node a step means: by a name this work gave, or by its id. */
async function find(work, id) {
  const node = work.names.get(id) || (await figma.getNodeByIdAsync(id));
  if (!node || node.removed) { throw new Error("nothing is called " + id); }
  if (!own(node)) { throw new Error(id + " is not in my copy"); }
  return node;
}

async function fonts(node) {
  if (node.type !== "TEXT") { throw new Error("that is no text"); }
  const all = node.characters.length ? node.getRangeAllFontNames(0, node.characters.length) : [node.fontName];
  for (const font of all) { await figma.loadFontAsync(font); }
}

async function change(node, step) {
  if (step.name) { node.name = step.name; }
  if (step.words !== undefined || step.size || step.bold !== undefined || step.align) {
    await fonts(node);
    if (step.bold !== undefined) {
      const family = node.fontName === figma.mixed ? "Inter" : node.fontName.family;
      const font = { family, style: step.bold ? "Bold" : "Regular" };
      await figma.loadFontAsync(font);
      node.fontName = font;
    }
    if (step.words !== undefined) { node.characters = step.words; }
    if (step.size) { node.fontSize = step.size; }
    if (step.align) { node.textAlignHorizontal = step.align.toUpperCase(); }
  }
  if (step.w || step.h) {
    if (node.type === "TEXT") { node.textAutoResize = step.h ? "NONE" : "HEIGHT"; }
    node.resize(step.w || node.width, step.h || node.height);
  }
  if (step.x !== undefined) { node.x = step.x; }
  if (step.y !== undefined) { node.y = step.y; }
  if (step.fill) { node.fills = [paint(step.fill)]; }
  if (step.round !== undefined && "cornerRadius" in node) { node.cornerRadius = step.round; }
  if (step.opacity !== undefined) { node.opacity = step.opacity; }
}

/** A place right of everything on the page. */
function free() {
  return Math.max(0, ...figma.currentPage.children.map((node) => node.x + node.width)) + 100;
}

async function put(work, node, step) {
  if (step.in) {
    const parent = await find(work, step.in);
    if (!("appendChild" in parent)) { node.remove(); throw new Error(step.in + " can hold nothing"); }
    parent.appendChild(node);
  } else {
    // Only a frame can stand alone: it becomes one of Mikuda's own.
    if (step.do !== "frame") { node.remove(); throw new Error("say in which frame"); }
    node.setPluginData(MARK, "own");
    node.x = free();
    work.root = node;
  }
  await change(node, step.in ? step : { ...step, x: undefined, y: undefined });
  if (step.as) { work.names.set(step.as, node); }
}

/** Everything a step can be. Anything else is refused. */
const STEPS = {
  frame: (work, step) => put(work, figma.createFrame(), step),
  box: (work, step) => put(work, figma.createRectangle(), step),
  oval: (work, step) => put(work, figma.createEllipse(), step),
  async text(work, step) {
    await figma.loadFontAsync(INTER);
    await figma.loadFontAsync(THICK);
    const node = figma.createText();
    node.fontName = INTER;
    await put(work, node, step);
  },
  async set(work, step) { await change(await find(work, step.id), step); },
  async copy(work, step) {
    const from = await find(work, step.id);
    if (from === own(from)) { throw new Error("the whole frame is not copied again"); }
    const node = from.clone();
    from.parent.appendChild(node);
    await change(node, step);
    if (step.as) { work.names.set(step.as, node); }
  },
  async order(work, step) {
    const node = await find(work, step.id);
    if (node === own(node)) { throw new Error("the whole frame stays where it is"); }
    if (step.to === "front") { node.parent.appendChild(node); } else { node.parent.insertChild(0, node); }
  },
  async remove(work, step) {
    const node = await find(work, step.id);
    if (node === own(node)) { throw new Error("the whole frame is not removed"); }
    node.remove();
  },
};

const works = new Map();
const DO = {
  /** A frame to work in: Mikuda's own, or a copy of what is selected. */
  async begin({ work, last }) {
    works.clear();
    const now = { names: new Map(), root: null };
    works.set(work, now);
    const chosen = figma.currentPage.selection;
    let copied = false;
    if (chosen.length > 1) { throw new Error("several"); }
    if (chosen.length === 1) {
      now.root = own(chosen[0]);
      if (!now.root) {
        // The whole frame it is in, as a part alone makes no design.
        let from = chosen[0];
        while (from.parent && from.parent.type !== "PAGE" && from.parent.type !== "SECTION") { from = from.parent; }
        if (from.type !== "FRAME") { throw new Error("no frame"); }
        now.root = from.clone();
        figma.currentPage.appendChild(now.root);
        now.root.x = free();
        now.root.name = from.name + " (Mikuda)";
        now.root.setPluginData(MARK, "own");
        copied = true;
      }
    } else if (last) {
      const node = await figma.getNodeByIdAsync(last);
      if (node && !node.removed && own(node) === node) { now.root = node; }
    }
    return { root: now.root && now.root.id, copied, things: now.root ? describe(now.root) : [] };
  },
  async plan({ work, steps }) {
    const now = works.get(work);
    if (!now) { throw new Error("over"); }
    let done = 0;
    let why = null;
    for (const step of steps) {
      try {
        if (!Object.prototype.hasOwnProperty.call(STEPS, step.do)) { throw new Error("unknown"); }
        await STEPS[step.do](now, step);
        done += 1;
      } catch (error) {
        why = String((error && error.message) || error).slice(0, 200);
        break;
      }
    }
    // No steps: only what is there now.
    return { done, why, things: !steps.length && now.root && !now.root.removed ? describe(now.root) : [] };
  },
  async end({ work }) {
    const now = works.get(work);
    if (!now) { throw new Error("over"); }
    works.delete(work);
    figma.commitUndo();
    if (!now.root || now.root.removed) { return { root: null, things: [] }; }
    figma.viewport.scrollAndZoomIntoView([now.root]);
    return { root: now.root.id, things: describe(now.root) };
  },
};

(async () => {
  let answer = null;
  for (;;) {
    let asked = null;
    try {
      const got = await fetch(`http://localhost:${PORT}/figma`, { method: "POST", body: JSON.stringify({ code: CODE, answer }) });
      if (got.status === 403) {
        tell("Mikuda does not know this plugin.", "Add it again from Mikuda: Settings, Skills, Figma.");
        await nap(5000);
        continue;
      }
      asked = await got.json();
      answer = null;
    } catch {
      tell("Mikuda is not open.", "Open it, and this connects by itself.");
      await nap(2000);
      continue;
    }
    if (!asked.do) { tell("Connected to Mikuda.", "Leave this open while Mikuda works. It changes only copies."); continue; }
    tell("Mikuda is working…");
    answer = { number: asked.number };
    try {
      if (!Object.prototype.hasOwnProperty.call(DO, asked.do)) { throw new Error("unknown"); }
      answer.ok = await DO[asked.do](asked);
    } catch (error) {
      answer.no = String((error && error.message) || error).slice(0, 200);
    }
  }
})();
