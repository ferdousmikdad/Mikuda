/* Small signs for the apps, drawn by us so they are easy to find. The names
   and marks belong to their makers. A sign is a colour and either a letter or
   shapes; an app without one gets its first letter on
   a colour that is always the same for it. */
const appSign = (() => {
  const P = (d, fill) => `<path d="${d}" fill="${fill || "#fff"}" stroke="none"/>`;
  const L = (d, color, width) => `<path d="${d}" fill="none" stroke="${color || "#fff"}" stroke-width="${width || 2}"/>`;
  const R = (x, y, w, h, fill, r) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r || 0}" fill="${fill || "#fff"}" stroke="none"/>`;
  const C = (x, y, r, fill) => `<circle cx="${x}" cy="${y}" r="${r}" fill="${fill || "#fff"}" stroke="none"/>`;
  const sheet = (color, fold) => P("M6 1.5h8.5L20 7v13.5a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-17a2 2 0 0 1 2-2z", color) + P("M14.5 1.5 20 7h-5.5z", fold);
  const DARK = "#2a2a2a";
  const SIGNS = {
    google: ["#fff", L("M19 12h-7M18.9 12a7 7 0 0 1-1.9 4.8", "#4285f4", 3) + L("M17 16.8A7 7 0 0 1 5.9 15.4", "#34a853", 3) + L("M5.9 15.4a7 7 0 0 1 0-6.8", "#fbbc04", 3) + L("M5.9 8.6A7 7 0 0 1 16.6 6.7", "#ea4335", 3)],
    gmail: ["#fff", R(3, 8, 4, 11, "#4285f4") + R(17, 8, 4, 11, "#34a853") + P("M3 8.6V6.4C3 4.7 5 3.9 6.3 5L12 9.4 17.7 5C19 3.9 21 4.7 21 6.4v2.2l-9 6.8z", "#ea4335")],
    calendar: ["#fff", R(3.5, 3.5, 17, 17, "#4285f4", 2.5) + R(6.5, 7.5, 11, 10, "#fff", 1) + L("M9 10.2h2.6l-1.3 1.9c2 0 1.9 2.8-.1 2.8-.7 0-1.1-.2-1.4-.6M13.6 10.8l1.4-.8v5", "#4285f4", 1.2)],
    drive: [DARK, P("M2 15 8.5 3.5 12 9.6 5.5 21z", "#34a853") + P("M8.5 3.5h7L22 15h-7z", "#fbbc04") + P("M5.5 21 9 15h13l-3.5 6z", "#4285f4")],
    docs: [DARK, sheet("#4285f4", "#a6c5fa") + R(7.5, 11, 9, 1.5) + R(7.5, 14, 9, 1.5) + R(7.5, 17, 6, 1.5)],
    sheets: [DARK, sheet("#34a853", "#a8dab5") + L("M7.5 11h9v7h-9zM7.5 14.5h9M12 11v7", "#fff", 1.4)],
    slides: [DARK, sheet("#fbbc04", "#fde293") + L("M7.5 11.5h9v6h-9z", "#fff", 1.6)],
    whatsapp: ["#25d366", L("M4 20l1.3-4A8 8 0 1 1 8.300 18.900z", "#fff", 1.8) + P("M9 7.800c.5-.4 1-.3 1.200.200l.6 1.300c.2.4-.5 1-.5 1.300.5 1.200 1.500 2.100 2.700 2.600.4 0 .9-.9 1.300-.7l1.400.7c.5.300.4.8.1 1.300-1.900 2.600-8.900-2.500-6.800-6.700z")],
    slack: ["#fff", L("M9.500 4.500v8", "#36c5f0", 3.200) + L("M19.500 9.500h-8", "#2eb67d", 3.200) + L("M14.500 19.500v-8", "#ecb22e", 3.200) + L("M4.500 14.500h8", "#e01e5a", 3.200)],
    zapier: ["#ff4f00", L("M12 4v16M4 12h16M6.400 6.400l11.200 11.200M17.600 6.400 6.400 17.600", "#fff", 2.4)],
    linear: ["#5e6ad2", L("M4.500 14 10 19.500M4 9.500 14.500 20M6 6l12 12M9.500 4 20 14.500", "#fff", 1.8)],
    atlassian: ["#fff", P("M8.500 10.500c.4-.5 1-.4 1.300.200L14 19.500a.8.8 0 0 1-.7 1.200H7.500z", "#2684ff") + P("M11.300 3.600c.3-.5 1-.5 1.300 0L20.500 19.500a.8.8 0 0 1-.7 1.200h-5.200L10.500 12c-1-2.500-.6-5.500.8-8.400z", "#0052cc")],
    clickup: ["#fff", L("M5 11.500 12 5l7 6.500", "#fd71af", 3) + L("M5 16c4 4.500 10 4.500 14 0", "#7b68ee", 3)],
    monday: ["#fff", L("M4.500 16.500 8 8", "#f62b54", 3.6) + L("M11 16.500 14.500 8", "#ffcc00", 3.6) + C(18.800, 15.700, 2.200, "#00ca72")],
    ticktick: ["#4772fa", L("M19.500 10a8 8 0 1 1-5-5.700", "#fff", 2) + L("M8.500 11.500 12 15l7.500-8.500", "#fff", 2.4)],
    todoist: ["#e44332", L("M5 7.500l4 2.300 9-5.200M5 12.300l4 2.300 9-5.200M5 17.100l4 2.300 9-5.200", "#fff", 1.7)],
    notion: ["#fff", L("M5 5.500 16 4.500l3 2.200v12.800l-12 .7-2-2.700z", "#111", 1.6) + L("M10 16V9.500l5 6.200V9", "#111", 1.7)],
    airtable: ["#fff", P("M11.200 4.300a2 2 0 0 1 1.600 0l7.200 3-7.200 3a2 2 0 0 1-1.600 0L4 7.300z", "#fcb400") + P("M13 12.200l7.500-3v7.500l-7.500 3z", "#18bfff") + P("M3.500 9.200l7 3.200-7 4.300z", "#f82b60")],
    coda: ["#f46a54", "C"],
    craft: ["#fff", P("M11 11H4a7 7 0 0 1 7-7z", "#f365f7") + P("M13 4h7a7 7 0 0 1-7 7z", "#1a7cff") + P("M4 13h7v7a7 7 0 0 1-7-7z", "#0a3e8c") + P("M13 13a7 7 0 0 1 7 7h-7z", "#0a3e8c")],
    dropbox: ["#0061ff", P("M7.300 4.500l4.700 3-4.700 3-4.600-3zM16.700 4.500l4.600 3-4.600 3-4.700-3zM7.300 10.500l4.700 3-4.700 3-4.600-3zM16.700 10.500l4.600 3-4.600 3-4.700-3zM12 14.500l4.700 3-4.700 3-4.700-3z")],
    gitbook: ["#346ddb", L("M4 11l8 4.500 8-4.500-8-4.500zM4 11v3.500l8 4.500 8-4.500", "#fff", 1.7)],
    canva: ["#00c4cc", "C"],
    figma: [DARK, P("M12 3H9a3 3 0 0 0 0 6h3z", "#f24e1e") + P("M12 3h3a3 3 0 0 1 0 6h-3z", "#ff7262") + P("M12 9H9a3 3 0 0 0 0 6h3z", "#a259ff") + C(15, 12, 3, "#1abcfe") + P("M12 15H9a3 3 0 1 0 3 3z", "#0acf83")],
    gamma: ["#6b2ff0", "G"],
    higgsfield: ["#d1fe17", "H", "#111"],
    miro: ["#ffd02f", L("M6 5l3 5-3 9M11 5l3 5-3 9M16 5l3 5-3 9", "#050038", 2)],
    mobbin: ["#111", "M"],
    cloudinary: ["#3448c5", P("M7 18a4 4 0 0 1-.6-7.900A6 6 0 0 1 17.800 9.600 4.300 4.300 0 0 1 17.500 18z")],
    calendly: ["#006bff", "C"],
    fireflies: ["#a01fd0", "F"],
    granola: ["#b2c248", "G", "#1c1c1c"],
    attio: ["#111", "A"],
    close: ["#1463ff", "C"],
    intercom: ["#286efa", L("M6 7v7M10 5.500v10M14 5.500v10M18 7v7M6 17.500c3.500 2.500 8.500 2.500 12 0", "#fff", 1.6)],
    klaviyo: ["#232426", P("M4 6h16l-4 5 4 5H4z")],
    framer: ["#0055ff", P("M6 3h12v6h-6zM6 9h6l6 6h-6v6l-6-6z")],
    github: ["#24292f", P("M12 20.500c-5 0-8.500-2.600-8.500-7.600 0-1.900.6-3.300 1.500-4.400-.3-1.300-.2-3 .3-4.500 1.700.1 3.200.9 4.300 1.700a11 11 0 0 1 4.800 0c1.100-.8 2.600-1.600 4.300-1.700.5 1.500.6 3.200.3 4.500.9 1.100 1.500 2.500 1.500 4.400 0 5-3.500 7.600-8.500 7.600z") + C(9, 13.500, 1.500, "#24292f") + C(15, 13.500, 1.500, "#24292f")],
    sentry: ["#362d59", L("M4 18.500h3.500C7.500 15 6.500 13 8 10.500L12 4l8 14.500h-4.500C15.500 14 13 10.500 9.500 9", "#fff", 1.7)],
    supabase: ["#1c1c1c", P("M13 2.500v8h7.500L11 21.500v-8H3.500z", "#3ecf8e")],
    vercel: ["#111", P("M12 5l8.500 14.500h-17z")],
    webflow: ["#146ef5", P("M21 7l-6 11h-5l2.300-4.500C10.300 16.300 7.500 18 3.500 18v-4.300s2.500-.1 4-1.700h-4V7H8v3.500L9.800 7h3.400v3.500L15 7z")],
    wix: ["#111", "W"],
    wordpress: ["#21759b", C(12, 12, 8.500) + L("M6 8.500l3.300 8.500L12 9.500l2.700 7.500L18 8.500", "#21759b", 1.8)],
    paypal: ["#fff", P("M8 3h6.500c3 0 4.700 1.700 4.200 4.500-.6 3.500-3 5-6.200 5H9.800L8.800 18H4.900z", "#003087") + P("M11.500 13.500h2c3.200 0 5.500-1.500 6.200-5 .9 1 .9 2.300.6 3.600-.7 3-2.800 4.400-5.800 4.400h-1.200l-.8 4.500H8.800l.4-2.500h.7z", "#0095df")],
    stripe: ["#635bff", "S"],
  };
  const PLAIN = ["#3b5bdb", "#0b7285", "#2b8a3e", "#a14a00", "#c2255c", "#862e9c", "#5f3dc4", "#495057", "#a61e4d", "#1864ab"];
  return (app) => {
    const [color, shape, ink] = SIGNS[app.id] || [];
    const tile = el("span", "apptile");
    if (!color) {
      tile.textContent = [...app.title][0].toUpperCase();
      if (app.sign !== "own") {
        const sum = [...app.id].reduce((all, one) => (all * 31 + one.charCodeAt(0)) % 9973, 7);
        tile.style.background = PLAIN[sum % PLAIN.length];
        tile.style.color = "#fff";
      }
      return tile;
    }
    tile.style.background = color;
    if (shape.length === 1) { tile.textContent = shape; tile.style.color = ink || "#fff"; return tile; }
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    svg.innerHTML = shape;
    tile.append(svg);
    return tile;
  };
})();
