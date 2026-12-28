<p align="center"><img src="app-icon.png" width="128" alt="NapZip"></p>

<h1 align="center">NapZip</h1>

<p align="center"><b>افتح الملفات المضغوطة وأنشئها على ويندوز، بواجهة عربية</b></p>

<p align="center">
  <a href="https://github.com/Napbeatz/NapZip/releases/latest"><img alt="تنزيل" src="https://img.shields.io/github/v/release/Napbeatz/NapZip?label=%D8%AA%D9%86%D8%B2%D9%8A%D9%84&color=2b7fe0"></a>
  <img alt="Windows 10 / 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-1763c6">
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-ffc23c"></a>
</p>

<div dir="rtl" align="right">

<p align="center"><img src="docs/screenshots/main.png" alt="ملف مضغوط مفتوح في NapZip مع معاينة صورة"></p>

## المزايا

- 📂 **يفتح** ZIP و7Z وRAR وTAR وGZ وBZ2 وXZ وZST وISO وCAB وغيرها، والملفات المقسمة.
- 🗜️ **يضغط** إلى ZIP و7Z وTAR وGZ، مع كلمة سر (AES-256) وتقسيم لأجزاء.
- 🧠 **فك ذكي** ينشئ مجلدًا فقط إذا كانت الملفات ستتبعثر.
- 👁️ **معاينة** الصور وPDF والنصوص بدون فك.
- 🔤 **إصلاح الأسماء العربية** في ملفات ZIP القديمة.
- 🗂️ **أكثر من ملف مفتوح** في تبويبات.
- ✏️ **إضافة وحذف وإعادة تسمية** داخل الملف المضغوط، مع تراجع. وإذا عدّلت على ملف فتحته منه يُحدَّث داخله.
- 🔄 **تحويل** الصيغ، و📦 **فك أو تحويل أو فحص** مجموعة كاملة، و🔍 **بحث** داخل كل الملفات المضغوطة في مجلد.
- 🛡️ **فحص السلامة**، وتنبيه للبرامج المتنكرة بشكل مستندات.
- 🖱️ أوامر في مستكشف الملفات · 🌙 داكن وفاتح · 🔄 تحديث تلقائي · 💻 نسخة لأجهزة ARM.

<table><tr>
<td><img src="docs/screenshots/compress.png" alt="نافذة ضغط الملفات"></td>
<td><img src="docs/screenshots/home.png" alt="الشاشة الرئيسية"></td>
</tr></table>

## التثبيت

1. افتح [صفحة آخر إصدار](https://github.com/Napbeatz/NapZip/releases/latest).
2. نزّل `NapZip_x.x.x_x64-setup.exe` لأغلب الأجهزة، أو `arm64-setup.exe` لأجهزة ARM مثل Snapdragon.
3. شغّل ملف التثبيت. لا يحتاج صلاحيات مدير.

> قد يعرض ويندوز تنبيه SmartScreen لأن البرنامج غير موقّع بشهادة تجارية: اضغط «مزيد من المعلومات» ثم «تشغيل على أي حال».

**ليكون البرنامج الافتراضي:** الإعدادات ← «فتح إعدادات ويندوز»، ثم اختر الصيغ.

**أوامر الزر الأيمن في ويندوز 11:** تحت «إظهار مزيد من الخيارات»، ثم NapZip.

## الخصوصية والأمان

- يعمل بدون إنترنت. الاتصال الوحيد: البحث عن تحديث من صفحة الإصدارات هنا.
- كلمات السر المحفوظة يشفّرها ويندوز لحسابك على جهازك، ولا تفتح على جهاز آخر.
- كلمة السر تُمرَّر للمحرك بشكل خاص، ولا تظهر في قائمة البرامج العاملة.
- التنبيهات تعتمد على أسماء الملفات، و**ليست بديلًا عن برنامج الحماية**.
- إذا نُسيت كلمة سر ملف مضغوط فلا يمكن استرجاعها.

## الاقتراحات والمشاكل

افتح [Issue](https://github.com/Napbeatz/NapZip/issues).

</div>

---

## Build from source

NapZip is a Tauri 2 app (Rust + plain HTML/CSS/JavaScript) around the official 7-Zip engine. The interface is in Arabic.

Requirements: Windows 10/11, [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 26, the Visual Studio C++ build tools, and 7-Zip (only to unpack the engine).

```powershell
npm ci
npm run vendor                  # icons, font and PDF viewer for offline use
node scripts/engine.mjs x64     # official 7-Zip engine, checked by SHA-256
npx tauri build
```

| Folder | What's inside |
|---|---|
| `core/` | Everything done with archives: listing, extracting, creating, editing, names, warnings |
| `src-tauri/` | The desktop app, saved passwords and the installer hooks |
| `src/` | The interface |
| `design/` | Icon drawings |
| `tests/` | Interface check in Chrome with demo data |

Tests: `cargo test --manifest-path core/Cargo.toml` (set `NAPZIP_7Z` to the path of `7z.exe`) and `node tests/smoke.mjs`.

## License

NapZip is under the [MIT](LICENSE) license. It ships with [7-Zip](https://www.7-zip.org) by Igor Pavlov, unmodified, under the GNU LGPL with the unRAR restriction (see `engine/License.txt` in the installed app); its source code is [here](https://github.com/ip7z/7zip). Icons: [Lucide](https://lucide.dev) (ISC). Font: [IBM Plex Sans Arabic](https://github.com/IBM/plex) (SIL OFL). PDF preview: [PDF.js](https://mozilla.github.io/pdf.js/) (Apache 2.0).
