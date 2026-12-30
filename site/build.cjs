// Puts the website together in target/site, with the installer inside it.
// Run installer/build.ps1 first, then: node site/build.cjs
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

const root = path.join(__dirname, '..');
const out = path.join(root, 'target', 'site');
const at = (...p) => path.join(root, ...p);

const sha = (bytes) => crypto.createHash('sha256').update(bytes).digest('hex');

const setup = fs.readFileSync(at('target', 'installer', 'Mikuda-Setup.exe'));
const values = {
  version: /^version = "(.+?)"/m.exec(fs.readFileSync(at('Cargo.toml'), 'utf8'))[1],
  size: (setup.length / 1e6).toFixed(1),
  hash: sha(setup),
  // In the links, so that a browser never keeps an old installer or an old look.
  stamp: sha(setup).slice(0, 8),
  look: sha(fs.readFileSync(path.join(__dirname, 'style.css'))).slice(0, 8),
  count: sha(fs.readFileSync(path.join(__dirname, 'count.js'))).slice(0, 8),
  stars: sha(fs.readFileSync(path.join(__dirname, 'stars.js'))).slice(0, 8),
  pick: sha(fs.readFileSync(path.join(__dirname, 'download.js'))).slice(0, 8),
};
// The Mac file, once installer/mac/build.sh made it on a Mac.
const dmgFile = at('target', 'installer', 'Mikuda.dmg');
const dmg = fs.existsSync(dmgFile) ? fs.readFileSync(dmgFile) : null;
values.mac = dmg
  ? `<li><svg><use href="#i-laptop"/></svg><h3>Mac <em class="early">Early</em></h3><p>macOS 14 or newer, Apple chip or Intel. It hears you, speaks, and can click and type for you, but is not tested enough yet. The voice is one more download inside Mikuda, 519 MB.</p><a class="pill blue" href="/download/Mikuda.dmg?v=${sha(dmg).slice(0, 8)}" download>Download, ${(dmg.length / 1e6).toFixed(1)} MB</a></li>`
  : '<li><svg><use href="#i-laptop"/></svg><h3>Mac</h3><p>Not ready yet. There will be a file here when it works on a real Mac.</p><span class="pill off">Coming soon</span></li>';
// The Windows zip, made by installer/build.ps1 next to the installer. Without it, the page leaves the zip out.
const zipFile = at('target', 'installer', 'Mikuda-Portable.zip');
const zip = fs.existsSync(zipFile) ? fs.readFileSync(zipFile) : null;
const zipLink = zip ? `/download/Mikuda-Portable.zip?v=${sha(zip).slice(0, 8)}` : '';
values.zip = zip
  ? `<p class="alt">No installer? Get the <a href="${zipLink}" download>portable zip</a>, ${(zip.length / 1e6).toFixed(1)} MB. Unpack it and open Start Mikuda.</p>`
  : '';
values.ziplink = zipLink;
values.ziphash = zip ? `<br>Zip SHA-256 <code>${sha(zip)}</code>` : '';
values.machash = dmg ? `<br>Mac SHA-256 <code>${sha(dmg)}</code>` : '';
// The download menu in the first screen: one line for each file there is.
const item = (os, icon, title, line, href, label, note) =>
  `<a data-os="${os}" data-icon="${icon}" data-label="${label}" data-note="${note}" href="${href}" download><svg><use href="${icon}"/></svg><span><b>${title}</b>${line}</span></a>`;
values.dlmenu =
  item('windows', '#i-windows', 'Windows installer', `Windows 10 and 11 · ${(setup.length / 1e6).toFixed(1)} MB`, `/download/Mikuda-Setup.exe?v=${values.stamp}`, 'Download for Windows', `Free for Windows 10 and 11 · ${values.size} MB · Mac and the zip are in the menu`) +
  (dmg
    ? item('mac', '#i-laptop', 'Mac disk image', `macOS 14 or newer · Early · ${(dmg.length / 1e6).toFixed(1)} MB`, `/download/Mikuda.dmg?v=${sha(dmg).slice(0, 8)}`, 'Download for Mac', `Free for macOS 14 or newer, Apple chip or Intel · ${(dmg.length / 1e6).toFixed(1)} MB · Early · Windows is in the menu`)
    : '<span class="off"><svg><use href="#i-laptop"/></svg><span><b>Mac</b>Coming soon</span></span>') +
  (zip ? item('zip', '#i-windows', 'Windows portable zip', `No installer · ${(zip.length / 1e6).toFixed(1)} MB`, zipLink, '', '') : '');
for (const part of ['head', 'foot', 'github', 'icons', 'apps']) {
  values[part] = fs.readFileSync(path.join(__dirname, 'parts', part + '.html'), 'utf8').trim();
}
const fill = (text) => {
  let last;
  do {
    last = text;
    text = text.replace(/\{\{(\w+)\}\}/g, (_, name) => {
      if (!(name in values)) throw new Error('No value for ' + name);
      return values[name];
    });
  } while (text !== last);
  return zip ? text : text.replace(/<!--zip-->[\s\S]*?<!--\/zip-->/g, '');
};

fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(path.join(out, 'download'), { recursive: true });
for (const page of ['index', 'docs', 'privacy', 'skydive-alternative', '404']) {
  const text = fs.readFileSync(path.join(__dirname, page + '.html'), 'utf8');
  fs.writeFileSync(path.join(out, page + '.html'), fill(text));
}
for (const name of ['style.css', 'count.js', 'stars.js', 'download.js', '_headers', 'robots.txt', 'sitemap.xml', 'llms.txt', 'img']) {
  fs.cpSync(path.join(__dirname, name), path.join(out, name), { recursive: true });
}
fs.copyFileSync(at('docs', 'images', 'how-it-works.png'), path.join(out, 'img', 'how-it-works.png'));
fs.copyFileSync(at('assets', 'mikuda.ico'), path.join(out, 'favicon.ico'));
fs.copyFileSync(at('THIRD-PARTY-NOTICES.md'), path.join(out, 'third-party-notices.txt'));
fs.writeFileSync(path.join(out, 'download', 'Mikuda-Setup.exe'), setup);
if (dmg) fs.writeFileSync(path.join(out, 'download', 'Mikuda.dmg'), dmg);
if (zip) fs.writeFileSync(path.join(out, 'download', 'Mikuda-Portable.zip'), zip);
console.log(`target/site is ready: Mikuda ${values.version}, installer ${values.size} MB, ${values.hash}`);
