// NapZip — draws the app and archive icons from design/*.svg.
// Small sizes use simpler drawings, so they stay clear in lists and the taskbar.
//   npm run icons      (needs Chrome; the results are kept in the repository)
import { readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const svg = (n) => readFileSync(join(root, 'design', `${n}.svg`), 'utf8');
const executablePath = ['/usr/bin/google-chrome', 'C:/Program Files/Google/Chrome/Application/chrome.exe'].find(existsSync);
const browser = await chromium.launch({ executablePath });
const pg = await browser.newPage();

async function png(name, size) {
  await pg.setViewportSize({ width: Math.max(size, 16), height: Math.max(size, 16) });
  await pg.setContent(`<style>*{margin:0}svg{display:block;width:${size}px;height:${size}px}</style>${svg(name)}`);
  return pg.screenshot({ omitBackground: true, clip: { x: 0, y: 0, width: size, height: size } });
}
function ico(images) {
  const head = Buffer.alloc(6 + 16 * images.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(images.length, 4);
  let at = head.length;
  images.forEach(([size, data], i) => {
    const o = 6 + 16 * i;
    head[o] = head[o + 1] = size >= 256 ? 0 : size;
    head.writeUInt16LE(1, o + 4);
    head.writeUInt16LE(32, o + 6);
    head.writeUInt32LE(data.length, o + 8);
    head.writeUInt32LE(at, o + 12);
    at += data.length;
  });
  return Buffer.concat([head, ...images.map((x) => x[1])]);
}
const SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256];
const app = (s) => (s <= 20 ? 'app-icon-16' : s <= 40 ? 'app-icon-32' : 'app-icon');
const arc = (s) => (s <= 40 ? 'archive-icon-32' : 'archive-icon');
const out = join(root, 'src-tauri', 'icons');
mkdirSync(out, { recursive: true });
const set = async (pick) => { const r = []; for (const s of SIZES) r.push([s, await png(pick(s), s)]); return ico(r); };
writeFileSync(join(out, 'icon.ico'), await set(app));
writeFileSync(join(out, 'archive.ico'), await set(arc));
for (const [f, s] of [['32x32.png', 32], ['128x128.png', 128], ['128x128@2x.png', 256]]) writeFileSync(join(out, f), await png(app(s), s));
mkdirSync(join(root, 'src', 'img'), { recursive: true });
writeFileSync(join(root, 'src', 'img', 'logo.png'), await png('app-icon', 256));
writeFileSync(join(root, 'src', 'img', 'archive.png'), await png('archive-icon', 256));
writeFileSync(join(root, 'app-icon.png'), await png('app-icon', 512));
await browser.close();
console.log('✓ icons ready');
