// NapZip — interface check in real Chrome, with the Windows side replaced by demo data.
//   npm ci && npm run vendor && node tests/smoke.mjs
//   SHOTS=shots node tests/smoke.mjs   → also saves screenshots
import { createServer } from 'node:http';
import { readFileSync, existsSync, mkdirSync } from 'node:fs';
import { join, dirname, extname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const SHOTS = process.env.SHOTS ? join(root, process.env.SHOTS) : null;
if (SHOTS) mkdirSync(SHOTS, { recursive: true });
const types = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.png': 'image/png', '.woff2': 'font/woff2', '.wasm': 'application/wasm' };
const csp = JSON.parse(readFileSync(join(root, 'src-tauri', 'tauri.conf.json'), 'utf8')).app.security.csp;
const server = createServer((req, res) => {
  const p = join(root, 'src', decodeURIComponent(new URL(req.url, 'http://x').pathname).replace(/^\/$/, '/index.html'));
  if (!p.startsWith(join(root, 'src')) || !existsSync(p)) { res.writeHead(404); return res.end(); }
  res.writeHead(200, { 'content-type': types[extname(p)] || 'application/octet-stream', 'content-security-policy': csp });
  res.end(readFileSync(p));
}).listen(0);
const url = `http://127.0.0.1:${server.address().port}/`;
const executablePath = ['/usr/bin/google-chrome', '/usr/bin/google-chrome-stable', 'C:/Program Files/Google/Chrome/Application/chrome.exe'].find(existsSync);
const browser = await chromium.launch({ executablePath });
let failures = 0;
const check = (ok, msg) => { console.log(`${ok ? '✓' : '✗'} ${msg}`); if (!ok) failures++; };

// A one-page PDF, made with Chrome itself.
const maker = await browser.newPage();
await maker.setContent('<html dir="rtl"><body style="font:20px sans-serif"><h1>تقرير التدريب</h1><p>صفحة تجربة</p></body></html>');
const pdf = (await maker.pdf({ format: 'A5' })).toString('base64');
await maker.setContent('<body style="margin:0;height:100vh;background:linear-gradient(#8fd0ff,#e8f6ff 60%,#3f8f5a 60%)">');
await maker.setViewportSize({ width: 480, height: 320 });
const photo = (await maker.screenshot()).toString('base64');
await maker.close();

const f = (p, s, k, m, x = {}) => ({ p, d: false, s, k, m, e: false, ...x });
const demo = {
  pdf, photo,
  main: { kind: 'zip', encrypted: false, namesEncrypted: false, volumes: 0, comment: '', method: 'Deflate', packed: 18874368, total: 47185920, editable: true, codepage: 1256, bomb: false, entries: [
    f('خطة التدريب 2026.pdf', 2411724, 1900544, '2026-12-20 09:14'), f('جدول الاختبارات.xlsx', 88064, 71680, '2026-12-19 13:40'), f('ملاحظات.txt', 1843, 912, '2026-12-21 08:02'),
    f('صور/المعمل 1.jpg', 4194304, 4110417, '2026-12-18 10:22'), f('صور/المعمل 2.jpg', 3984588, 3900702, '2026-12-18 10:23'), f('صور/قديمة/2019.jpg', 1048576, 1010000, '2019-03-02 11:00'),
    f('العروض/مقدمة.pptx', 9437184, 5242880, '2026-12-15 12:30'), { p: 'فارغ', d: true, s: 0, k: 0, m: '2026-12-15 12:30', e: false },
    f('فاتورة.pdf.exe', 812000, 402000, '2026-12-22 03:11', { r: 'disguised' }) ] },
  big: { kind: '7z', encrypted: false, namesEncrypted: false, volumes: 0, comment: '', method: 'LZMA2', packed: 9e8, total: 2e9, editable: true, codepage: null, bomb: false,
    entries: Array.from({ length: 60000 }, (_, i) => f(`مجلد ${i % 40}/ملف ${i}.txt`, i * 7, i * 3, '2026-01-01 10:00')) },
};
const mock = (demo) => {
  const calls = (window.__calls = []), subs = (window.__subs = {});
  const unlocked = new Set(); let main = demo.main;
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const emit = (window.__emit = (n, payload) => (subs[n] || []).forEach((fn) => fn({ payload })));
  const vault = [];
  window.__TAURI__ = {
    core: { invoke: async (cmd, a = {}) => {
      calls.push([cmd, a]);
      const base = (p) => p.split('\\').pop();
      switch (cmd) {
        case 'open_archive': { await wait(5); const n = base(a.path), locked = /سري/.test(n) && !unlocked.has(a.path);
          if (/تالف/.test(n)) throw 'damaged';
          return { path: a.path, name: n, stem: n.replace(/\.\w+$/, ''), locked, listing: locked ? null : JSON.parse(JSON.stringify(/كبير/.test(n) ? demo.big : main)) }; }
        case 'unlock': if (a.password !== '123') return false; unlocked.add(a.path); return true;
        case 'preview': if (/pdf$/.test(a.item)) return { kind: 'pdf', data: demo.pdf, cut: false }; if (/jpg$/.test(a.item)) return { kind: 'image', data: 'data:image/png;base64,' + demo.photo, cut: false }; return { kind: 'text', data: 'اجتماع اليوم الساعة 10\n<b>مراجعة الجداول</b>', cut: false };
        case 'extract': if (/ناقص/.test(a.path) && !window.__nas) throw 'partial:D:\\out\\ناقص'; if (/سري/.test(a.path) && !unlocked.has(a.path)) throw 'needPassword';
          for (let i = 0; i <= 100; i += 20) { emit('job', { id: a.id, pct: i, file: 'صور/المعمل 1.jpg' }); await wait(window.__slow || 4); if (window.__cancelled) throw 'cancelled'; }
          return { folder: 'D:\\out', select: null, files: 8, warnings: [], kept: !!(a.recycle && window.__nas) };
        case 'cancel_job': window.__cancelled = true; return null;
        case 'compress': if (window.__exists) { window.__exists = false; throw 'exists'; } return { file: a.opts.dest, parts: a.opts.volume ? 3 : 1, size: 5e6, sourceSize: 2e7, skipped: [] };
        case 'convert': return { file: a.opts.dest, parts: 1, size: 5e6, sourceSize: 2e7, skipped: [] };
        case 'test_archive': if (/تالف/.test(a.path)) throw 'damaged'; return null;
        case 'undo_edit': main = window.__before; return null;
        case 'close_now': window.__closed = true; return null;
        case 'held_changed': return window.__held || [];
        case 'held_save': if (a.to === null) { if (window.__heldErr) { const e = window.__heldErr; window.__heldErr = null; throw e; } window.__held = []; return null; } window.__held = []; return a.to + '\\x.txt';
        case 'held_ignore': window.__held = []; return null;
        case 'delete_items': window.__before = main; main = { ...main, entries: main.entries.filter((e) => !a.items.some((i) => e.p === i || e.p.startsWith(i + '/'))) }; return { value: null, undo: true };
        case 'rename_item': { const to = a.item.replace(/[^/]+$/, a.name); main = { ...main, entries: main.entries.map((e) => ({ ...e, p: e.p === a.item ? to : e.p })) }; return { value: to, undo: true }; }
        case 'add_files': return { value: null, undo: false };
        case 'open_item': return null;
        case 'search_archives': emit('search-hit', { path: 'D:\\أرشيف\\تدريب.zip', name: 'تدريب.zip', items: [demo.main.entries[3]], count: 1, problem: null }); emit('search-hit', { path: 'D:\\x.zip', name: 'x.zip', items: [], count: 0, problem: 'locked' }); return 1;
        case 'sort_paths': { const arc = a.paths.filter((p) => /\.(zip|7z|rar)$/.test(p)); return { archives: arc, all: a.paths, other: arc.length < a.paths.length, folders: a.paths.some((p) => !/\.\w+$/.test(p)) }; }
        case 'find_archives': return a.paths.flatMap((p) => /\.\w+$/.test(p) ? [p] : ['D:\\أرشيف\\تدريب.zip', 'D:\\أرشيف\\سري.7z', 'D:\\أرشيف\\تالف.zip']);
        case 'sources_info': return { size: 2e7, folder: 'D:\\العمل', name: 'العمل' };
        case 'archive_path': return `${a.folder}\\${a.name}.${a.ext}`;
        case 'pick_files': return a.archives ? ['D:\\أرشيف\\تدريب.zip'] : ['D:\\العمل\\تقرير.docx', 'D:\\العمل\\جدول.xlsx'];
        case 'pick_folders': return ['D:\\أرشيف'];
        case 'vault_list': return vault.map((v, id) => ({ id, label: v }));
        case 'vault_add': vault.push(a.label); return null;
        case 'vault_remove': vault.splice(a.id, 1); return null;
        case 'take_tasks': return window.__tasks ? window.__tasks.splice(0) : [];
        case 'check_update': if (a.auto) window.__auto = true; await wait(window.__updWait || 1); if (window.__upd === 'fail') throw 'x'; return window.__upd || null;
        default: return null;
      }
    } },
    event: { listen: async (n, fn) => { (subs[n] ||= []).push(fn); return () => {}; } },
    window: { getCurrentWindow: () => ({ isMaximized: async () => false, onResized: async () => {}, minimize() {}, toggleMaximize() {}, close() { window.__closed = true; }, startDragging() {} }) },
  };
};
async function page({ theme = 'dark', file = '', tasks = null, size = { width: 1240, height: 800 } } = {}) {
  const ctx = await browser.newContext({ viewport: size, locale: 'ar-SA', colorScheme: theme });
  const pg = await ctx.newPage(); const errors = [];
  pg.on('pageerror', (e) => errors.push(String(e)));
  pg.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  await pg.addInitScript(mock, demo);
  if (tasks) await pg.addInitScript((t) => { window.__tasks = t; }, tasks);
  await pg.goto(url + file);
  return { pg, errors, ctx };
}
const drop = (pg, paths) => pg.evaluate((p) => window.__emit('tauri://drag-drop', { paths: p }), paths);
const calls = (pg, n) => pg.evaluate((n) => window.__calls.filter((c) => c[0] === n).map((c) => c[1]), n);
const shot = async (pg, n) => { if (SHOTS) { await pg.waitForTimeout(350); await pg.screenshot({ path: join(SHOTS, n) }); } };
const noToasts = (pg) => pg.evaluate(() => document.querySelectorAll('.toast').forEach((t) => t.remove()));
const text = (pg, s) => pg.textContent(s);

// ---------------- opening and browsing
{
  const { pg, errors, ctx } = await page();
  check(await pg.isVisible('#homeOpen') && !(await pg.isVisible('#browse')), 'home screen shows');
  await shot(pg, 'home.png');
  await drop(pg, ['D:\\أرشيف\\تدريب.zip']);
  await pg.waitForSelector('#list .rw');
  let rows = await pg.$$eval('#list .rw bdi', (r) => r.map((x) => x.textContent));
  check(rows.length === 7 && rows.slice(0, 3).join() === 'العروض,صور,فارغ', `dropped archive opens, folders first: ${rows.join(' | ')}`);
  check((await text(pg, '#notes')).includes('متنكر') && (await text(pg, '#notes')).includes('أُصلحت أسماء'), 'warns about a disguised program, and says names were fixed');
  await pg.dblclick('#list .rw:has-text("صور")');
  check((await text(pg, '#crumbs')).includes('صور') && (await pg.$$('#list .rw')).length === 3, 'double-click opens a folder');
  await pg.click('#list .rw:has-text("المعمل 1")');
  await pg.waitForSelector('#pv img');
  await shot(pg, 'main.png');
  check(await pg.evaluate(() => { const b = document.querySelector('.bar'); return b.scrollWidth <= b.clientWidth && document.querySelector('#bTest span:last-child').offsetWidth > 0; }), 'toolbar fits, with its labels, in the usual window size');
  await pg.keyboard.press('Backspace');
  check(await pg.$$eval('#list .rw.on bdi', (x) => x[0].textContent) === 'صور', 'Backspace goes up and keeps the folder selected');
  await pg.click('#list .rw:has-text("خطة التدريب")');
  await pg.waitForSelector('#pv canvas');
  const ink = await pg.$eval('#pv canvas', (c) => { const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 4) if (d[i] < 100) n++; return n; });
  check(ink > 200, 'PDF preview draws the page');
  await pg.click('#list .rw:has-text("ملاحظات")');
  await pg.waitForSelector('#pv pre');
  check((await text(pg, '#pv pre')).includes('<b>'), 'text preview shows the file as text');
  await pg.fill('#q', 'المعمل 2');
  await pg.waitForFunction(() => document.querySelectorAll('#list .rw').length === 1);
  check(true, 'search finds a file in any folder');
  await pg.fill('#q', ''); await pg.waitForFunction(() => document.querySelectorAll('#list .rw').length === 7);

  // extract
  await pg.click('#list .rw:has-text("ملاحظات")');
  await pg.click('#list .rw:has-text("جدول")', { modifiers: ['Control'] });
  check((await text(pg, '#bExtractT')) === 'فك المحدد (2)', 'button follows the selection');
  await pg.click('#bExtract'); await pg.waitForSelector('.toast.success');
  check((await calls(pg, 'extract'))[0].items.length === 2 && (await calls(pg, 'reveal')).length === 1, 'extracts the selected files and shows the folder');
  await noToasts(pg);
  await pg.keyboard.press('Escape');
  await pg.evaluate(() => { window.__slow = 200; });
  await pg.click('#bExtract'); await pg.waitForSelector('#job:not([hidden])'); await pg.waitForTimeout(150);
  await shot(pg, 'extracting.png');
  await pg.click('#jobStop'); await pg.waitForSelector('#job', { state: 'hidden' });
  check((await calls(pg, 'cancel_job')).length === 1 && !(await pg.$('.toast.error')), 'a job can be cancelled quietly');
  await pg.evaluate(() => { window.__slow = 0; window.__cancelled = false; });
  await pg.click('#bExtractTo'); await pg.waitForSelector('#xMode'); await pg.click('#xMode [data-v=folder]'); await pg.click('#mBtns .primary'); await pg.waitForSelector('.toast.success');
  check((await calls(pg, 'extract')).at(-1).mode === 'folder', 'extract options are used');
  await noToasts(pg);

  // edit
  await pg.click('#list .rw:has-text("ملاحظات")'); await pg.keyboard.press('F2');
  check(!(await pg.isVisible('#modal')) && await pg.evaluate(() => { const i = document.querySelector('#rn'), b = i.getBoundingClientRect(), r = document.querySelector('.rw.on').getBoundingClientRect(); return document.activeElement === i && b.top >= r.top && b.bottom <= r.bottom && b.left >= r.left && b.right <= r.right && i.value.slice(i.selectionStart, i.selectionEnd) === 'ملاحظات'; }), 'F2 renames on the row, not in a window, with the name selected and the extension left out');
  await shot(pg, 'rename.png');
  await pg.fill('#rn', 'لا.txt'); await pg.keyboard.press('Escape');
  check(!(await pg.$('#rn')) && !(await calls(pg, 'rename_item')).length && await pg.$$eval('.rw.on', (x) => x.length) === 1, 'Escape leaves the old name and the selection');
  await pg.click('#list .rw.on .nm bdi'); await pg.waitForSelector('#rn'); check(true, 'one click on the selected file renames it');
  await pg.evaluate(() => { const l = document.querySelector('#list'); l.dispatchEvent(new Event('scroll')); }); await pg.waitForTimeout(60);
  check(await pg.evaluate(() => document.activeElement.id === 'rn'), 'scrolling keeps the name being typed');
  await pg.keyboard.press('Escape');
  await pg.click('#list .rw:has-text("جدول") .nm bdi'); await pg.waitForTimeout(650);
  check(!(await pg.$('#rn')), 'the click that selects a file does not rename it');
  await pg.dblclick('#list .rw.on .nm bdi'); await pg.waitForTimeout(650);
  check(!(await pg.$('#rn')) && (await calls(pg, 'open_item')).length === 1, 'a double-click on the selected file opens it, without renaming');
  await pg.evaluate(() => { window.__calls.length = 0; });
  await pg.click('#list .rw:has-text("ملاحظات")'); await pg.keyboard.press('F2');
  await pg.fill('#rn', 'ملاحظات جديدة.txt'); await pg.click('#list .rw:has-text("جدول")');
  await pg.waitForSelector('#list .rw:has-text("ملاحظات جديدة")');
  check((await calls(pg, 'rename_item')).length === 1 && (await text(pg, '.rw.on')).includes('جدول'), 'a click elsewhere saves the name and keeps the new selection');
  await pg.click('#list .rw:has-text("ملاحظات")'); await pg.keyboard.press('F2');
  await pg.fill('#rn', 'ملاحظات.txt'); await pg.keyboard.press('Enter');
  await pg.waitForSelector('#list .rw.on:has-text("ملاحظات.txt")');

  // select all, also with an Arabic keyboard (Ctrl+A arrives as Ctrl+ش)
  const all = (arabic) => arabic ? pg.evaluate(() => { const e = new KeyboardEvent('keydown', { key: 'ش', code: 'KeyA', ctrlKey: true, bubbles: true, cancelable: true }); document.activeElement.dispatchEvent(e); return e.defaultPrevented; }) : pg.keyboard.press('Control+a');
  for (const arabic of [false, true]) {
    const kb = arabic ? 'Arabic' : 'English';
    await pg.click('#list .rw:has-text("ملاحظات")'); await pg.waitForSelector('#pv pre');
    await pg.click('#pv pre'); const stopped = await all(arabic);
    check(await pg.evaluate(() => { const s = getSelection(), p = document.querySelector('#pv pre'); return s.toString().trim() === p.textContent.trim() && p.contains(s.anchorNode) && p.contains(s.focusNode); }) && stopped !== false && await pg.$$eval('.rw.on', (x) => x.length) === 1, `select all in the preview takes its text only (${kb} keyboard)`);
    await pg.focus('#list'); await all(arabic);
    check(await pg.$$eval('.rw.on', (x) => x.length) === 7 && !(await pg.evaluate(() => getSelection().toString())), `select all in the list takes every file, and no text (${kb} keyboard)`);
  }
  await pg.click('#list .rw:has-text("ملاحظات")'); await pg.keyboard.press('F2');
  await pg.fill('#rn', 'ملاحظات جديدة.txt'); await pg.keyboard.press('Enter');
  await pg.waitForSelector('#list .rw.on:has-text("ملاحظات جديدة")'); check(true, 'F2 renames');
  await pg.focus('#list'); await pg.keyboard.press('Delete'); await pg.click('#mBtns .primary');
  await pg.waitForFunction(() => document.querySelectorAll('#list .rw').length === 6); check(true, 'Delete removes after asking');
  await noToasts(pg);
  await pg.dblclick('#list .rw:has-text("فاتورة")');
  check((await text(pg, '#modal')).includes('فيروسات') && !(await calls(pg, 'open_item')).length, 'a disguised program is not opened without a warning');
  await pg.keyboard.press('Escape');
  await pg.click('#list .rw:has-text("جدول")', { button: 'right' });
  check(await pg.isVisible('#ctx'), 'right-click menu opens'); await pg.keyboard.press('Escape');
  await drop(pg, ['D:\\جديد.docx']); await pg.waitForSelector('#mBtns .primary');
  await pg.click('#mBtns .primary'); await pg.waitForSelector('.toast.success');
  check((await calls(pg, 'add_files')).length === 1, 'dropping a file on an open archive can add it');
  await pg.keyboard.press('Control+Comma'); await pg.waitForSelector('.sets');
  await pg.fill('#vaP', 'x'); await pg.click('#vaAdd'); await pg.waitForSelector('#setVault li');
  const about = await text(pg, '.sets');
  check(!/@/.test(about), 'no personal details in the settings page');
  await pg.click('#mX');
  const ids = await pg.$$eval('[id]', (e) => e.map((x) => x.id));
  check(new Set(ids).size === ids.length, 'element ids are unique');
  check(!errors.length, errors.length ? `console errors: ${errors.join(' | ')}` : 'no console errors');
  await ctx.close();
}

// ---------------- passwords
{
  const { pg, errors, ctx } = await page({ theme: 'light' });
  await drop(pg, ['D:\\سري.7z']); await pg.waitForSelector('#pw');
  await pg.fill('#pw', 'خطأ'); await pg.keyboard.press('Enter'); await pg.waitForSelector('#pwMsg:not([hidden])');
  check((await text(pg, '#pwMsg')).includes('غير صحيحة'), 'a wrong password is reported and can be retried');
  await pg.fill('#pw', '123'); await pg.keyboard.press('Enter'); await pg.waitForSelector('#list .rw');
  check(true, 'the right password opens the archive');
  await drop(pg, ['D:\\تالف.zip']); await pg.waitForFunction(() => document.querySelector('#mBody').textContent.includes('تالف'));
  check(await pg.isVisible('#list .rw'), 'a damaged file is explained, and the open one stays');
  check(!errors.length, errors.join(' | ') || 'no console errors (light)');
  await ctx.close();
}

// ---------------- compress
{
  const { pg, errors, ctx } = await page({ tasks: [{ verb: 'compress', paths: ['D:\\العمل\\تقرير.docx', 'D:\\العمل\\جدول.xlsx'] }] });
  await pg.waitForSelector('#cName'); check(true, 'Explorer\'s "compress with options" opens the dialog');
  await shot(pg, 'compress.png');
  const inside = await pg.evaluate(() => { const c = document.querySelector('.modal-card'); return c.scrollWidth <= c.clientWidth + 1; });
  check(inside, 'compress dialog fits its width');
  await pg.fill('#cPw', 'سر'); await pg.click('#mBtns .primary');
  check((await text(pg, '#cMsg')).includes('الإنجليزي'), 'an Arabic password for ZIP is refused with the reason');
  await pg.click('#cFmt [data-v="7z"]'); await pg.check('#cHide'); await pg.selectOption('#cSplit', '18'); await pg.click('#cTplSave');
  check(await pg.$$eval('#cTpl option', (o) => o.length) === 2, 'options can be kept as a template');
  await pg.evaluate(() => { window.__exists = true; });
  await pg.click('#mBtns .primary'); await pg.waitForFunction(() => document.querySelector('#mTitle').textContent.includes('بالاسم نفسه'));
  await pg.click('#mBtns .primary'); await pg.waitForSelector('.toast.success');
  const c = (await calls(pg, 'compress')).at(-1).opts;
  check(c.format === '7z' && c.hideNames && c.volume === 18 * 1048576 && c.password === 'سر' && c.verify, 'compress gets every option');
  check(!(await pg.evaluate(() => JSON.stringify(localStorage))).includes('"سر"'), 'the password is not kept in the settings');
  await noToasts(pg);

  // many archives
  await drop(pg, ['D:\\a.zip', 'D:\\سري.7z', 'D:\\تالف.zip']); await pg.waitForSelector('#bList li');
  await pg.click('#bOp [data-v=test]'); await pg.click('#bGo'); await pg.waitForSelector('#bList .no');
  await pg.click('#bOp [data-v=extract]'); await pg.click('#bGo'); await pg.waitForSelector('#bPw:not([hidden])');
  await shot(pg, 'batch.png');
  check((await text(pg, '#bList')).includes('يحتاج كلمة سر'), 'batch goes on past a locked file and offers its password');
  await pg.click('#bPw'); await pg.fill('#pw', '123'); await pg.keyboard.press('Enter'); await pg.waitForFunction(() => document.querySelectorAll('#bList li').length === 1 && !document.querySelector('#modal').hidden);
  check(true, 'after the password, only what is left stays in the list');
  await pg.keyboard.press('Escape');

  // search in many archives
  await pg.click('#toolSearch'); await pg.click('#sPick'); await pg.fill('#sQ', 'المعمل'); await pg.click('#sGo'); await pg.waitForSelector('.hit button');
  check((await text(pg, '#sSt')).includes('نتيجة واحدة'), 'search looks inside archives');
  await shot(pg, 'search.png');
  await pg.click('.hit button'); await pg.waitForSelector('#list .rw.on');
  check((await text(pg, '#list .rw.on')).includes('المعمل 1'), 'a result opens its archive on that file');
  await pg.click('#bConvert'); await pg.click('#mBtns .primary'); await pg.waitForSelector('.toast.success'); check((await calls(pg, 'convert')).length === 1, 'convert runs');
  check(!errors.length, errors.join(' | ') || 'no console errors (dialogs)');
  await ctx.close();
}

// ---------------- tabs, undo, changed files, closing, updates
{
  const { pg, errors, ctx } = await page();
  const names = () => pg.$$eval('#tabs .tab bdi', (b) => b.map((x) => x.textContent).join());
  await drop(pg, ['D:\\أ\\واحد.zip']); await pg.waitForSelector('#list .rw');
  await pg.dblclick('#list .rw:has-text("صور")'); await pg.click('#list .rw:has-text("المعمل 2")');
  await pg.evaluate(() => { window.__tasks = [{ verb: 'open', paths: ['D:\\ب\\اثنان.zip'] }]; window.__emit('tasks'); });
  await pg.waitForFunction(() => document.querySelectorAll('#tabs .tab').length === 2);
  check(await names() === 'واحد.zip,اثنان.zip' && (await text(pg, '#tabs .on')).includes('اثنان') && (await text(pg, '#crumbs')).includes('اثنان'), 'a second archive opens in its own tab');
  await shot(pg, 'tabs.png');
  await pg.click('#tabs .tab:first-child [role=tab]');
  check((await text(pg, '#crumbs')).includes('صور') && (await text(pg, '#list .rw.on')).includes('المعمل 2'), 'the first one is still open, in the same folder with the same selection');
  await pg.keyboard.press('Control+Tab'); check((await text(pg, '#crumbs')).includes('اثنان'), 'Ctrl+Tab goes to the next one');
  await drop(pg, ['D:\\أ\\واحد.zip']); await pg.click('#mBtns .primary'); await pg.waitForFunction(() => cur.info.name === 'واحد.zip');
  check(await names() === 'واحد.zip,اثنان.zip', 'opening the same file again goes to its tab');
  await pg.evaluate(() => { window.__slow = 150; }); await pg.click('#crumbs button'); await pg.keyboard.press('Escape');
  await pg.click('#bExtract'); await pg.waitForSelector('#job:not([hidden])');
  await pg.evaluate(() => { window.__tasks = [{ verb: 'open', paths: ['D:\\ثلاثة.zip'] }]; window.__emit('tasks'); });
  await pg.waitForFunction(() => cur.info && cur.info.name === 'ثلاثة.zip'); check(await pg.isVisible('#job'), 'an archive opens while a job runs on another');
  await pg.evaluate(() => window.__emit('close-asked')); await pg.waitForSelector('#ask:not([hidden])');
  await shot(pg, 'closing.png');
  await pg.click('#ask .primary'); check(!(await pg.evaluate(() => window.__closed)) && await pg.isVisible('#job'), 'closing in the middle of a job asks, and can be called off');
  await pg.waitForSelector('.toast.success'); await pg.evaluate(() => { window.__slow = 0; }); await noToasts(pg);
  await pg.click('#tabs .on [data-x]'); check(await pg.$$eval('#tabs .tab', (t) => t.length) === 2, 'a tab closes with its button');
  await pg.click('#brand'); check(await pg.isVisible('#home') && await pg.isVisible('#tabs'), 'the home screen, with the open files still there');
  await shot(pg, 'home-tabs.png');
  await pg.click('#tabs .tab:first-child [role=tab]');

  await pg.click('#list .rw:has-text("ملاحظات")'); await pg.keyboard.press('Delete'); await pg.click('#mBtns .primary');
  await pg.waitForFunction(() => document.querySelectorAll('#list .rw').length === 6);
  await pg.click('.toast button'); await pg.waitForFunction(() => document.querySelectorAll('#list .rw').length === 7); check(true, 'a deleted file comes back with undo');
  await pg.click('#list .rw:has-text("ملاحظات")'); await pg.keyboard.press('Delete'); await pg.click('#mBtns .primary');
  await pg.waitForFunction(() => document.querySelectorAll('#list .rw').length === 6); await pg.keyboard.press('Control+z');
  await pg.waitForFunction(() => document.querySelectorAll('#list .rw').length === 7); check(true, 'and with Ctrl+Z'); await noToasts(pg);
  await pg.fill('#q', '٢٠٢٦'); await pg.waitForFunction(() => document.querySelectorAll('#list .rw').length === 1); check(true, 'Arabic digits find English ones'); await pg.keyboard.press('Escape');

  await pg.evaluate(() => { window.__heldErr = 'busy'; window.__held = [{ id: '1-1', time: 5, item: 'صور/خطاب.docx', archive: 'D:\\ب\\اثنان.zip' }]; window.dispatchEvent(new Event('focus')); });
  await pg.waitForSelector('#ask:not([hidden])'); await shot(pg, 'changed.png');
  await pg.click('#ask .primary'); await pg.waitForSelector('#ask .msg'); check((await text(pg, '#ask .msg')).includes('برنامج آخر'), 'a change that cannot be saved is explained, and not lost');
  await pg.click('#ask .primary'); await pg.waitForSelector('.toast.success'); check((await calls(pg, 'held_save')).at(-1).to === null, 'a file changed after it was opened goes back into its archive'); await noToasts(pg);

  await pg.click('#btnNew'); await pg.waitForSelector('#cPw'); await pg.fill('#cPw', 'abc'); await pg.mouse.click(5, 400);
  await pg.waitForSelector('#ask:not([hidden])'); await pg.keyboard.press('Escape'); check(await pg.inputValue('#cPw') === 'abc' && await pg.isVisible('#modal'), 'a click outside does not lose what was typed');
  await pg.keyboard.press('Escape'); await pg.click('#ask .btn:last-child'); check(!(await pg.isVisible('#modal')), 'and it can still be closed without saving');
  await drop(pg, ['D:\\ناقص.zip']); await pg.click('#mBtns .primary'); await pg.waitForFunction(() => cur.info.name === 'ناقص.zip'); await pg.click('#bExtract'); await pg.waitForFunction(() => document.querySelector('#mTitle').textContent.includes('جزء'));
  await pg.click('#mBtns .primary'); check((await calls(pg, 'reveal')).at(-1).path === 'D:\\out\\ناقص', 'a damaged archive says what came out, and where');
  await pg.evaluate(() => { window.__nas = true; }); await pg.click('#bExtractTo'); await pg.check('#xRec'); await pg.click('#mBtns .primary'); await pg.waitForSelector('.toast'); check((await text(pg, '#toasts')).includes('بقي الأصل') && (await names()).includes('ناقص'), 'says so when the original could not go to the Recycle Bin'); await noToasts(pg);

  const upd = async () => { await pg.click('#btnSettings'); await pg.click('#setUpd'); };
  await pg.evaluate(() => { window.__updWait = 300; }); await upd(); check((await text(pg, '#mBody')).includes('جارٍ البحث'), 'looking for an update shows at once');
  await pg.waitForFunction(() => document.querySelector('#mBody').textContent.includes('أحدث إصدار')); check(true, 'and says when there is none'); await pg.click('#mBtns .primary');
  await pg.evaluate(() => { window.__upd = { version: '9.9.9', notes: '# x\n\n## ✨ الجديد\n\n- **ميزة:** وصف <b>\n' }; }); await upd();
  await pg.waitForSelector('.md li'); check((await text(pg, '#mTitle')).includes('9.9.9') && (await text(pg, '.md li')) === 'ميزة: وصف <b>' && await pg.isVisible('#updBar'), 'an update opens in a window with what is new');
  await shot(pg, 'update.png'); await pg.click('#mBtns .ghost');
  await pg.evaluate(() => { window.__upd = 'fail'; }); await upd(); await pg.waitForFunction(() => document.querySelector('#mBody').textContent.includes('تعذر الوصول')); await pg.click('#mBtns .primary');
  const log = await pg.evaluate(() => { logErr('extract', 'failed:D:\\سري\\خطاب سارة.docx: Access is denied. (os error 5)'); logErr('x', 'partial:D:\\سري'); logJs(new TypeError('bad "D:/سري" سارة')); return logRead().join('\n'); });
  check(!/سري|سارة|خطاب|D:/.test(log) && log.includes('os error 5'), 'the error log has no file names');
  await pg.evaluate(() => window.__emit('close-asked')); await pg.waitForFunction(() => window.__closed); check(true, 'with nothing to lose, the window closes at once');
  check(!errors.length, errors.join(' | ') || 'no console errors (tabs)');
  await ctx.close();
}

// ---------------- 60,000 files
{
  const { pg, ctx } = await page();
  await drop(pg, ['D:\\كبير.7z']); await pg.waitForSelector('#list .rw');
  const ms = await pg.evaluate(async () => { const t = performance.now(); document.querySelector('#q').value = 'ملف'; document.querySelector('#q').dispatchEvent(new Event('input')); await new Promise((r) => { const i = setInterval(() => { if (cur.rows.length >= 60000) { clearInterval(i); r(); } }, 5); }); return performance.now() - t; });
  const n = await pg.$$eval('#list .rw', (r) => r.length);
  check(ms < 2500 && n < 80, `60,000 files: search in ${Math.round(ms)} ms, ${n} rows drawn`);
  await ctx.close();
}

// ---------------- small window from Explorer
{
  const quick = (tasks) => page({ file: 'quick.html', tasks, size: { width: 480, height: 236 } });
  let { pg, errors, ctx } = await quick([{ verb: 'here', paths: ['D:\\سري.7z', 'D:\\a.zip'] }]);
  await pg.waitForSelector('#qPw'); await shot(pg, 'quick-password.png');
  await pg.fill('#qPw', '123'); await pg.keyboard.press('Enter'); await pg.waitForSelector('#qShow');
  check((await calls(pg, 'extract')).length === 3, 'small window: asks for the password, then extracts both files');
  check(await pg.evaluate(() => document.querySelector('.q-main').scrollHeight <= document.querySelector('.q-main').clientHeight + 1), 'small window: nothing is cut off');
  await pg.waitForFunction(() => window.__closed); check(!errors.length, errors.join(' | ') || 'small window closes by itself');
  await ctx.close();
  ({ pg, ctx } = await quick([{ verb: 'zip', paths: ['D:\\العمل\\a.docx', 'D:\\العمل\\b.docx'] }]));
  await pg.waitForFunction(() => window.__closed);
  check((await calls(pg, 'compress'))[0].opts.dest === 'D:\\العمل\\العمل.zip', 'small window: compresses to a ZIP named after the folder');
  await ctx.close();
}

// ---------------- narrow window
{
  const { pg, ctx } = await page({ size: { width: 760, height: 540 } });
  await drop(pg, ['D:\\أرشيف\\تدريب.zip']); await pg.waitForSelector('#list .rw');
  const spill = await pg.evaluate(() => [...document.querySelectorAll('.top,.bar,.path,.rw,.foot')].filter((e) => e.scrollWidth > e.clientWidth + 2).map((e) => e.className));
  check(!spill.length, spill.length ? `content spills: ${spill}` : 'smallest window: nothing spills out');
  await shot(pg, 'narrow.png');
  await ctx.close();
}

await browser.close(); server.close();
if (failures) { console.error(`\n✗ ${failures} check(s) failed`); process.exit(1); }
console.log('\n✓ all interface checks passed');
