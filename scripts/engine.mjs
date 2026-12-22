// NapZip — gets the official 7-Zip engine and checks it before use.
//   node scripts/engine.mjs x64|arm64     (Windows; needs 7z to unpack the official installer)
// The version and SHA-256 come from the official release page:
//   https://github.com/ip7z/7zip/releases/tag/26.06
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const VERSION = '26.06';
const SHA256 = {
  x64: '9b697f65ecc2d9b0152f5ee96d72dde522a7827690349d9307935dacf40f42ec',
  arm64: '036a00d478ef81f4b4b85fb37b0f934d558341f3f51aa7d36d2a26454740e625',
};
const arch = process.argv[2] || 'x64';
if (!SHA256[arch]) { console.error(`✗ Unknown processor: ${arch}`); process.exit(1); }
const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const name = `7z${VERSION.replace('.', '')}-${arch}.exe`;
const url = `https://github.com/ip7z/7zip/releases/download/${VERSION}/${name}`;

let data;
for (let i = 1; !data; i++) {
  try {
    const r = await fetch(url);
    if (!r.ok) throw new Error(`HTTP ${r.status}`);
    data = Buffer.from(await r.arrayBuffer());
  } catch (e) {
    if (i === 4) { console.error(`✗ Could not download ${url}: ${e.message}`); process.exit(1); }
    await new Promise((s) => setTimeout(s, i * 3000));
  }
}
const got = createHash('sha256').update(data).digest('hex');
if (got !== SHA256[arch]) { console.error(`✗ ${name} is not the official file\n  expected ${SHA256[arch]}\n  got      ${got}`); process.exit(1); }

const work = join(tmpdir(), `napzip-engine-${arch}`);
rmSync(work, { recursive: true, force: true });
mkdirSync(work, { recursive: true });
writeFileSync(join(work, name), data);
const seven = ['C:/Program Files/7-Zip/7z.exe'].find(existsSync) || '7z';
execFileSync(seven, ['x', '-y', '-bso0', `-o${join(work, 'x')}`, join(work, name)], { stdio: 'inherit' });
const out = join(root, 'engine');
mkdirSync(out, { recursive: true });
for (const f of ['7z.exe', '7z.dll', 'License.txt']) copyFileSync(join(work, 'x', f), join(out, f));
console.log(`✓ 7-Zip ${VERSION} (${arch}) checked and ready in engine/`);
