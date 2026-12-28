/* NapZip — shared by the main window and the small one */
'use strict';
const APP_VERSION='1.1.0';
const REPO='https://github.com/Napbeatz/NapZip';
const $=(s,r=document)=>r.querySelector(s),$$=(s,r=document)=>[...r.querySelectorAll(s)],byId=(id)=>document.getElementById(id);
const esc=(s)=>String(s??'').replace(/[&<>"']/g,(c)=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const ic=(n,cls='')=>`<svg class="ic ${cls}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${GLYPHS[n]||''}</svg>`;
const fillIcons=(r=document)=>$$('[data-ic]',r).forEach((el)=>{el.outerHTML=ic(el.dataset.ic)});
const TAURI=window.__TAURI__,DESKTOP=!!(TAURI&&TAURI.core&&TAURI.core.invoke);
const invoke=(cmd,args)=>DESKTOP?TAURI.core.invoke(cmd,args).catch((e)=>{logErr(cmd,e);throw e}):Promise.reject('failed:هذه نسخة عرض للواجهة');
const store={get(k,d){try{const v=localStorage.getItem('nz.'+k);return v==null?d:JSON.parse(v)}catch(e){return d}},set(k,v){try{localStorage.setItem('nz.'+k,JSON.stringify(v))}catch(e){}}};
/* The error log never holds names of files or folders: only the command, the error code, and the few words known to be safe. */
const LOG_SAFE=/os error \d+|0x[0-9a-f]{4,8}|headers error|data error|crc failed|unexpected end|unsupported method|can ?not open|access is denied|vault/gi,LOG_SKIP=/^(cancelled|needPassword|wrongPassword|exists|confirm|notFound|working)$/;
const logRead=()=>{const a=store.get('log',[]);return Array.isArray(a)?a:[]};
function logAdd(text){const a=logRead(),line=`${new Date().toISOString().slice(0,19).replace('T',' ')}  v${APP_VERSION}  ${String(text).slice(0,200)}`;if(a.length&&a[a.length-1].slice(19)===line.slice(19))return;a.push(line);store.set('log',a.slice(-60))}
function logErr(where,e){const s=String(e&&e.message||e);if(!LOG_SKIP.test(s))logAdd(`${where}: ${/^[a-zA-Z]+$/.test(s)?s:`${s.startsWith('partial:')?'partial':'failed'} ${(s.match(LOG_SAFE)||[]).join(', ')}`}`)}
const logJs=(e,file,line)=>logAdd(`${e&&e.name||'Error'}: ${e&&e.name?String(e.message).replace(/["'`«].*?["'`»]/g,'…').replace(/[^\x20-\x7e]+/g,'…'):''} @${String(file||(e&&e.stack||'').match(/js\/\w+\.js:\d+/)||'').split('/').pop()}${line?':'+line:''}`);
addEventListener('error',(e)=>{if(e.message&&!/ResizeObserver/.test(e.message))logJs(e.error,e.filename,e.lineno)});
addEventListener('unhandledrejection',(e)=>{if(e.reason instanceof Error)logJs(e.reason)});
const copyText=async(t)=>{try{await navigator.clipboard.writeText(t);return true}catch(e){return false}};
/* Each part of a path stands alone: neighbouring Arabic names would otherwise show in reverse order. */
const pathHtml=(p)=>String(p).split(/([\\/]+)/).map((x,i)=>i%2?esc(x):`<bdi>${esc(x)}</bdi>`).join('');
const baseName=(p)=>String(p).replace(/[\\/]+$/,'').split(/[\\/]/).pop()||p;
const dirName=(p)=>String(p).replace(/[\\/]+$/,'').replace(/[\\/][^\\/]*$/,'')||p;

/* ================= numbers and words ================= */
const WORDS={file:['ملف واحد','ملفان','ملفات','ملفًا'],folder:['مجلد واحد','مجلدان','مجلدات','مجلدًا'],item:['عنصر واحد','عنصران','عناصر','عنصرًا'],part:['جزء واحد','جزءان','أجزاء','جزءًا'],hit:['نتيجة واحدة','نتيجتان','نتائج','نتيجة']};
function count(n,what){const f=WORDS[what],m=n%100;return n===1?f[0]:n===2?f[1]:(m>=3&&m<=10)?`${n.toLocaleString('en-US')} ${f[2]}`:`${n.toLocaleString('en-US')} ${f[3]}`}
function fmtSize(b){if(b==null)return '—';if(b<1024)return `${b} B`;const u=['KB','MB','GB','TB'];let v=b/1024,i=0;while(v>=1024&&i<3){v/=1024;i++}return `${v<10?v.toFixed(1):Math.round(v)} ${u[i]}`}
const ltr=(s)=>`<bdi dir="ltr">${esc(s)}</bdi>`;

/* ================= errors ================= */
const ERR={needPassword:'الملف محمي بكلمة سر.',wrongPassword:'كلمة السر غير صحيحة.',passwordChars:'صيغة ZIP تقبل كلمة السر بالإنجليزي والأرقام والرموز فقط. غيّر كلمة السر، أو اختر صيغة 7Z.',
  notArchive:'هذا ليس ملفًا مضغوطًا، أو أنه تالف.',damaged:'الملف تالف أو ناقص. إذا كان من الإنترنت فأعد تنزيله.',missingVolume:'أحد الأجزاء غير موجود. ضع كل الأجزاء في مجلد واحد ثم أعد المحاولة.',
  unsupported:'هذا النوع غير مدعوم.',diskFull:'المساحة في القرص لا تكفي.',denied:'لا توجد صلاحية للكتابة هنا. اختر مجلدًا آخر.',busy:'الملف مفتوح في برنامج آخر. أغلقه ثم أعد المحاولة.',
  duplicate:'يوجد ملفان بالاسم نفسه، أو أن الملف المضغوط ضمن الملفات المختارة.',exists:'يوجد ملف بالاسم نفسه.',notFound:'الملف غير موجود. ربما نُقل أو حُذف.',readOnly:'لا يمكن التعديل داخل هذا النوع. حوّله إلى ZIP أو 7Z أولًا.',
  empty:'لا توجد ملفات.',cancelled:'أُلغيت العملية.',working:'توجد عملية جارية.',noEngine:'محرك 7-Zip غير موجود. أعد تثبيت البرنامج.'};
const partOf=(e)=>String(e).startsWith('partial:')?String(e).slice(8):null;
function errText(e){const s=String(e&&e.message||e);if(partOf(s))return 'الملف تالف أو ناقص، وفُكّ ما أمكن منه.';if(ERR[s])return ERR[s];if(s==='failed:vault')return 'تعذر حفظ كلمة السر.';return s.startsWith('failed:')&&s.length>7?`تعذر إكمال العملية: ${s.slice(7)}`:'تعذر إكمال العملية.'}
const isPw=(e)=>['needPassword','wrongPassword'].includes(String(e));

/* أ إ آ ا are one letter when searching; so are ة/ه, ى/ي/ئ and و/ؤ. ٢٠٢٦ finds 2026. */
const fold=(s)=>s.toLowerCase().replace(/[\u064B-\u0652\u0640ء]/g,'').replace(/[أإآ]/g,'ا').replace(/ة/g,'ه').replace(/[ىئ]/g,'ي').replace(/ؤ/g,'و').replace(/[٠-٩]/g,(c)=>c.charCodeAt(0)-1632).replace(/[۰-۹]/g,(c)=>c.charCodeAt(0)-1776);

/* ================= look ================= */
const look={theme:store.get('look','auto'),motion:store.get('motion','auto')};
const mqDark=matchMedia('(prefers-color-scheme: dark)'),mqCalm=matchMedia('(prefers-reduced-motion: reduce)');
const isDark=()=>look.theme==='auto'?mqDark.matches:look.theme==='dark';
let lookReady=false;
function applyLook(){const r=document.documentElement;r.dataset.theme=isDark()?'dark':'light';
  r.classList.toggle('calm',look.motion==='auto'?mqCalm.matches:look.motion==='calm');
  if(DESKTOP&&lookReady)invoke('window_theme',{dark:isDark()}).catch(()=>{})}
[mqDark,mqCalm].forEach((m)=>m.addEventListener('change',applyLook));
applyLook();

/* ================= jobs ================= */
let jobN=1;
const newId=()=>`${document.body.classList.contains('quick')?'q':'m'}${Date.now().toString(36)}-${jobN++}`;
const jobWatch=new Map();
if(DESKTOP)TAURI.event.listen('job',(e)=>{const w=jobWatch.get(e.payload.id);if(w)w(e.payload.pct,e.payload.file)}).catch(()=>{});
/* Runs a command as a job: `watch(percent, file)` follows it, `onId(id)` lets the caller stop it. */
async function runJob(cmd,args,watch,onId){const id=newId();if(watch)jobWatch.set(id,watch);if(onId)onId(id);
  try{return await invoke(cmd,{id,...args})}finally{jobWatch.delete(id)}}

/* ================= title bar ================= */
const WIN_MAX='<svg viewBox="0 0 10 10"><rect x=".5" y=".5" width="9" height="9" rx="1"/></svg>',
  WIN_RESTORE='<svg viewBox="0 0 10 10"><path d="M2.5 2.5v-1a1 1 0 0 1 1-1h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-1"/><rect x=".5" y="2.5" width="7" height="7" rx="1"/></svg>';
function initTitleBar(bar){const W=TAURI.window&&TAURI.window.getCurrentWindow&&TAURI.window.getCurrentWindow();if(!W)return;
  const mx=$('#winctl [data-w=max]');
  if(mx){const sync=async()=>{const m=await W.isMaximized().catch(()=>false);mx.innerHTML=m?WIN_RESTORE:WIN_MAX;mx.title=m?'استعادة':'تكبير';mx.setAttribute('aria-label',mx.title)};
    mx.onclick=()=>W.toggleMaximize();W.onResized(sync).catch(()=>{});sync()}
  $('#winctl [data-w=min]').onclick=()=>W.minimize();$('#winctl [data-w=close]').onclick=()=>W.close();TAURI.event.listen('close-asked',()=>{invoke('close_seen').catch(()=>{});onClose()}).catch(()=>{});
  bar.addEventListener('mousedown',(e)=>{if(e.button!==0||e.target.closest('button,input,label,select,a'))return;
    e.preventDefault();if(e.detail===2&&mx)W.toggleMaximize();else W.startDragging()})}
/* The browser's own menu (reload, save as…) has no place in an app. */
document.addEventListener('contextmenu',(e)=>{if(!e.target.closest('input,textarea,pre'))e.preventDefault()});
/* The shortcut letter, also when the keyboard is on Arabic: Ctrl+A arrives there as Ctrl+ش. */
const keyOf=(e)=>/^[\x21-\x7e]$/.test(e.key)?e.key.toLowerCase():/^Key[A-Z]$/.test(e.code)?e.code[3].toLowerCase():e.code==='Comma'?',':e.key.toLowerCase();
document.addEventListener('keydown',(e)=>{if(e.key==='F5'||((e.ctrlKey||e.metaKey)&&['r','p','u','s','g','j','w'].includes(keyOf(e))))e.preventDefault();
  // Select all never spreads over the whole window: only a field, or the previewed text being read.
  else if((e.ctrlKey||e.metaKey)&&keyOf(e)==='a'&&!e.target.matches('input,textarea')){e.preventDefault();const t=e.target.closest('pre');if(t)getSelection().selectAllChildren(t)}});
