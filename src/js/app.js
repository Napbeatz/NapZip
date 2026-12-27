/* NapZip — what is inside an archive: list, folders, selection, preview */
'use strict';

/* ================= messages and dialogs ================= */
const ui={
  toast(msg,type='info',action,ms=5000){const el=document.createElement('div');el.className='toast '+type;
    el.innerHTML=(type==='success'?ic('check'):type==='error'?ic('circle-alert'):ic('info'))+`<span class="t">${esc(msg)}</span>`;
    if(action){const b=document.createElement('button');b.textContent=action.text;b.onclick=()=>{action.fn();el.remove()};el.appendChild(b)}
    const box=byId('toasts');while(box.children.length>2)box.firstChild.remove();box.appendChild(el);setTimeout(()=>el.remove(),ms)},
  close:null,
  /* Resolves with the pressed button's value, or null when dismissed. */
  modal({title,html,buttons,wide,onOpen,lock}){if(this.close)this.close(null);
    return new Promise((res)=>{const m=byId('modal'),card=$('.modal-card',m),b=byId('mBody'),back=document.activeElement;
      card.classList.toggle('wide',!!wide);byId('mTitle').textContent=title;b.innerHTML=html;card.scrollTop=0;
      const done=(v)=>{if(this.close!==done)return;this.close=null;m.hidden=true;document.removeEventListener('keydown',key,true);if(back&&back.isConnected)back.focus();res(v)};
      const cancel=()=>{if(!(lock&&lock()))done(null)};
      const key=(e)=>{if(e.key==='Escape'){e.stopPropagation();cancel()}
        else if(e.key==='Enter'&&e.target.matches('input:not([type=checkbox])')){const p=$('#mBtns .primary');if(p&&!p.disabled){e.preventDefault();p.click()}}
        else if(e.key==='Tab'){const f=$$('button,input,select,summary,[tabindex="0"]',card).filter((x)=>!x.disabled&&x.offsetParent);if(!f.length)return;
          const a=f[0],z=f[f.length-1];if(e.shiftKey&&document.activeElement===a){e.preventDefault();z.focus()}else if(!e.shiftKey&&document.activeElement===z){e.preventDefault();a.focus()}}};
      this.close=done;document.addEventListener('keydown',key,true);
      const bb=byId('mBtns');bb.innerHTML='';
      (buttons||[{text:'حسنًا',cls:'primary',value:true}]).forEach((x)=>{const btn=document.createElement('button');btn.className='btn '+(x.cls||'');btn.textContent=x.text;if(x.id)btn.id=x.id;btn.onclick=()=>x.fn?x.fn(done,btn):done(x.value??null);bb.appendChild(btn)});
      byId('mX').onclick=cancel;m.onmousedown=(e)=>{if(e.target===m)cancel()};
      m.hidden=false;fillIcons(b);if(onOpen)onOpen(done);
      if(!card.contains(document.activeElement)){const f=$('input:not([type=checkbox])',b)||$('.primary',bb)||$('button',bb);if(f)f.focus()}})},
  alert(title,text){return this.modal({title,html:`<p style="margin:0">${esc(text)}</p>`})},
  confirm(title,text,yes,cls='primary'){return this.modal({title,html:`<p style="margin:0">${esc(text)}</p>`,buttons:[{text:yes,cls,value:true},{text:'إلغاء',cls:'ghost',value:null}]})},
};
const fail=(e)=>{if(String(e)!=='cancelled')ui.toast(errText(e),'error',null,8000)};

/* ================= jobs in the bottom bar (one at a time) ================= */
const work={busy:false,
  async run(title,cmd,args){if(this.busy){ui.toast('توجد عملية جارية. انتظر حتى تنتهي أو ألغها.');throw 'cancelled'}
    this.busy=true;document.body.classList.add('working');
    byId('jobTitle').textContent=title;byId('jobFile').textContent='';const bar=byId('jobBar'),fill=$('i',bar);fill.style.width='0';bar.classList.add('wait');
    const show=setTimeout(()=>{byId('job').hidden=false},180);let id=null;
    byId('jobStop').disabled=false;byId('jobStop').onclick=()=>{byId('jobStop').disabled=true;byId('jobFile').textContent='جارٍ الإلغاء…';if(id)invoke('cancel_job',{id}).catch(()=>{})};
    try{return await runJob(cmd,args,(p,f)=>{bar.classList.toggle('wait',p==null);if(p!=null){fill.style.width=p+'%';byId('jobTitle').textContent=`${title} ${p}%`}byId('jobFile').textContent=f?baseName(f):''},(x)=>{id=x})}
    finally{clearTimeout(show);byId('job').hidden=true;this.busy=false;document.body.classList.remove('working')}}};

/* ================= passwords ================= */
/* Asks until the password is right. True when the archive is unlocked. */
async function askPassword(path){let r=null;
  await ui.modal({title:'الملف محمي بكلمة سر',html:`<div class="form"><div class="f"><label for="pw"><bdi>${esc(baseName(path))}</bdi></label>
    <div class="withb"><input id="pw" class="inp" type="password" autocomplete="off" dir="auto" placeholder="كلمة السر"><button class="icon-btn" id="pwEye" title="إظهار" aria-label="إظهار كلمة السر"><span data-ic="eye"></span></button></div></div>
    <label class="ck"><input type="checkbox" id="pwSave"><span>حفظ كلمة السر<small class="muted">تُحفظ مشفّرة في حسابك على ويندوز، وتُجرَّب تلقائيًا على الملفات المحمية.</small></span></label>
    <div class="msg" id="pwMsg" hidden></div></div>`,
    buttons:[{text:'فتح',cls:'primary',fn:async(done,btn)=>{const pw=byId('pw').value,msg=byId('pwMsg');if(!pw)return byId('pw').focus();btn.disabled=true;btn.textContent='جارٍ التحقق…';msg.hidden=true;
      try{if(await runJob('unlock',{path,password:pw,save:byId('pwSave').checked})){r=true;return done(true)}msg.textContent=ERR.wrongPassword}
      catch(e){if(String(e)==='failed:vault'){r=true;done(true);ui.toast('فُتح الملف، لكن تعذر حفظ كلمة السر.','error');return}msg.textContent=errText(e)}
      if(!btn.isConnected)return;msg.hidden=false;btn.disabled=false;btn.textContent='فتح';byId('pw').select()}},{text:'إلغاء',cls:'ghost',value:null}],
    onOpen:()=>{byId('pwEye').onclick=()=>eye('pw')}});
  return r===true}
const eye=(id)=>{const i=byId(id);i.type=i.type==='password'?'text':'password';i.focus()};
/* Runs `fn`; when the archive needs a password, asks for it and tries again. */
async function withPassword(path,fn){for(;;){try{return await fn()}catch(e){if(!isPw(e))throw e;if(!await askPassword(path))throw 'cancelled'}}}

/* ================= the open archive ================= */
const cur={path:null,info:null,tree:null,dir:'',rows:[],sel:new Set(),at:0,anchor:0,q:'',sort:store.get('sort',['n',1]),side:store.get('side',true),shown:null};
const ROW=36;

/* Folders → their contents. Folders an archive only implies are added. */
function buildTree(entries){const dirs=new Map([['',[]]]),byPath=new Map();
  const dir=(p)=>{if(dirs.has(p))return;dirs.set(p,[]);let e=byPath.get(p);if(!e){e={p,d:true,s:0,k:0,m:''};byPath.set(p,e)}
    const i=p.lastIndexOf('/'),up=i<0?'':p.slice(0,i);dir(up);dirs.get(up).push(e)};
  for(const e of entries)if(e.d&&!byPath.has(e.p))byPath.set(e.p,e);
  for(const e of entries){if(e.d){dir(e.p);continue}const i=e.p.lastIndexOf('/'),up=i<0?'':e.p.slice(0,i);dir(up);dirs.get(up).push(e);byPath.set(e.p,e);
    for(let u=up;u;){const o=byPath.get(u);o.ts=(o.ts||0)+e.s;o.tk=(o.tk||0)+e.k;o.n=(o.n||0)+1;const j=u.lastIndexOf('/');u=j<0?'':u.slice(0,j)}}
  return{dirs,byPath}}
const nameOf=(p)=>p.slice(p.lastIndexOf('/')+1);
const collate=new Intl.Collator('ar',{numeric:true,sensitivity:'base'});
/* أ إ آ ا are one letter when searching; so are ة/ه and ى/ي. */
const fold=(s)=>s.toLowerCase().replace(/[\u064B-\u0652\u0640]/g,'').replace(/[أإآ]/g,'ا').replace(/ة/g,'ه').replace(/ى/g,'ي');

function computeRows(){const t=cur.tree;if(!t){cur.rows=[];return}
  let rows;if(cur.q){const w=fold(cur.q).split(/\s+/).filter(Boolean);rows=[...t.byPath.values()].filter((e)=>{const n=fold(nameOf(e.p));return w.every((x)=>n.includes(x))})}
  else rows=[...(t.dirs.get(cur.dir)||[])];
  const [k,d]=cur.sort,size=(e)=>e.d?e.ts||0:e.s,pack=(e)=>e.d?e.tk||0:e.k;
  const by={n:(a,b)=>collate.compare(nameOf(a.p),nameOf(b.p)),s:(a,b)=>size(a)-size(b),k:(a,b)=>pack(a)-pack(b),m:(a,b)=>a.m<b.m?-1:a.m>b.m?1:0}[k];
  rows.sort((a,b)=>(b.d-a.d)||by(a,b)*d||collate.compare(nameOf(a.p),nameOf(b.p)));cur.rows=rows}

const EXT={img:'png jpg jpeg gif webp bmp ico svg tif tiff heic avif psd ai',doc:'pdf doc docx xls xlsx ppt pptx txt md rtf csv odt ods odp epub html htm xml json',vid:'mp4 mkv avi mov webm wmv m4v',aud:'mp3 flac wav m4a aac ogg opus wma',arc:'zip rar 7z tar gz tgz bz2 xz iso cab zst'};
const kindOf=(p)=>{const e=(p.match(/\.([^./]+)$/)||[])[1]?.toLowerCase();if(!e)return'';for(const k in EXT)if(EXT[k].split(' ').includes(e))return k;return''};
function fileIcon(e){if(e.d)return ic('folder','dir');if(e.r)return ic('app-window','f-run');
  switch(kindOf(e.p)){case'img':return ic('image','f-img');case'doc':return ic('file-text','f-doc');case'vid':return ic('film','f-doc');case'aud':return ic('music','f-doc');case'arc':return ic('file-archive','f-arc')}return ic('file')}
const RISK={disguised:'متنكر',script:'سكربت'};

function drawList(){const list=byId('list'),pad=byId('vpad'),n=cur.rows.length;
  if(!n){endRename(false);pad.style.height='auto';const locked=cur.info&&!cur.info.listing;
    pad.innerHTML=locked?`<div class="empty">${ic('lock')}<div>أسماء الملفات محمية بكلمة سر.</div><button class="btn primary" id="unlockBtn">إدخال كلمة السر</button></div>`:
      `<div class="empty">${cur.q?ic('search-x'):ic('folder-open')}<div>${cur.q?'لا توجد نتائج.':'لا توجد ملفات هنا.'}</div></div>`;
    const u=byId('unlockBtn');if(u)u.onclick=unlockCurrent;return}
  pad.style.height=n*ROW+'px';
  const from=Math.max(0,Math.floor(list.scrollTop/ROW)-8),to=Math.min(n,Math.ceil((list.scrollTop+list.clientHeight)/ROW)+8);let h='';
  for(let i=from;i<to;i++){const e=cur.rows[i],size=e.d?e.ts:e.s,pack=e.d?e.tk:e.k,up=cur.q&&e.p.includes('/')?e.p.slice(0,e.p.lastIndexOf('/')):'';
    h+=`<div class="rw cols${cur.sel.has(e.p)?' on':''}${i===cur.at?' cur':''}" style="top:${i*ROW}px" data-i="${i}" role="option" aria-selected="${cur.sel.has(e.p)}"><span class="nm">${fileIcon(e)}<bdi title="${esc(nameOf(e.p))}">${esc(nameOf(e.p))}</bdi>${e.e?ic('lock','lk'):''}${RISK[e.r]?`<i class="tagx">${RISK[e.r]}</i>`:''}${up?`<small><bdi>${esc(up)}</bdi></small>`:''}</span><span class="num">${size==null||(e.d&&!size)?'':fmtSize(size)}</span><span class="num">${pack?fmtSize(pack):''}</span><span class="num">${esc(e.m)}</span></div>`}
  if(ren){for(const r of $$('.rw',pad))r.remove();pad.insertAdjacentHTML('afterbegin',h);placeRename()}else pad.innerHTML=h}
/* Marks the selection without rebuilding rows: a rebuilt row would lose the second click of a double-click. */
function markRows(){for(const r of $$('#vpad .rw')){const i=+r.dataset.i,on=cur.sel.has(cur.rows[i].p);r.classList.toggle('on',on);r.classList.toggle('cur',i===cur.at);r.setAttribute('aria-selected',on)}}
function drawHead(){const [k,d]=cur.sort;byId('lhead').innerHTML=[['n','الاسم'],['s','الحجم'],['k','بعد الضغط'],['m','آخر تعديل']].map(([x,t])=>`<button data-s="${x}">${t}${x===k?(d>0?ic('chevron-up'):ic('chevron-down')):''}</button>`).join('')}
function drawCrumbs(){const parts=cur.dir?cur.dir.split('/'):[];let p='';
  byId('crumbs').innerHTML=`<button data-p="" title="${esc(cur.path)}"><bdi>${esc(cur.info.name)}</bdi></button>`+parts.map((x)=>{p=p?p+'/'+x:x;return `${ic('chevron-left')}<button data-p="${esc(p)}"><bdi>${esc(x)}</bdi></button>`}).join('');byId('bUp').disabled=!cur.dir&&!cur.q}
function drawNotes(){const l=cur.info.listing,n=[];if(!l){byId('notes').innerHTML='';return}
  const bad=l.entries.filter((e)=>e.r==='disguised'),scr=l.entries.filter((e)=>e.r==='script');
  if(l.bomb)n.push(['bad','triangle-alert',`انتبه: هذا الملف صغير لكنه يتمدد إلى ${ltr(fmtSize(l.total))}، وقد يملأ القرص.`]);
  if(bad.length)n.push(['bad','triangle-alert',bad.length===1?`الملف <bdi>${esc(nameOf(bad[0].p))}</bdi> برنامج متنكر بشكل مستند. لا تفتحه إلا إذا كنت تثق بمصدره.`:`يوجد ${count(bad.length,'file')} على شكل مستندات وهي برامج. لا تفتحها إلا إذا كنت تثق بمصدرها.`,'risk']);
  else if(scr.length&&scr.length<=20)n.push(['warn','triangle-alert',`يحتوي على ${count(scr.length,'file')} من نوع سكربت أو اختصار، وهي تشغّل أوامر عند فتحها.`]);
  if(cur.info.locked)n.push(['info','lock','محتوى الملف محمي بكلمة سر.','unlock']);
  if([1256,720,65001].includes(l.codepage))n.push(['info','languages','أُصلحت أسماء الملفات العربية تلقائيًا.']);
  byId('notes').innerHTML=n.map(([c,i,t,a])=>`<div class="nt ${c}">${i==='lock'?ic('lock'):i==='languages'?ic('languages'):ic('triangle-alert')}<span>${t}</span>${a==='unlock'?'<button data-a="unlock">إدخال كلمة السر</button>':a==='risk'?'<button data-a="risk">عرضها</button>':''}</div>`).join('')}
function drawBar(){const l=cur.info.listing,n=cur.sel.size,ed=!!(l&&l.editable);
  byId('bExtractT').textContent=n?`فك المحدد (${n})`:'فك الضغط';byId('bExtract').disabled=byId('bExtractTo').disabled=!l&&!cur.info.locked;
  byId('bAdd').disabled=!ed;byId('bDelete').disabled=!ed||!n;byId('bRename').disabled=!ed||n!==1;
  byId('bSide').classList.toggle('on',cur.side);drawFoot()}
function drawFoot(){const l=cur.info&&cur.info.listing;let s='';
  if(cur.path&&l){const f=l.entries.filter((e)=>!e.d).length;s=`<span>${count(f,'file')}</span><span>${ltr(fmtSize(l.packed))} من أصل ${ltr(fmtSize(l.total))}${l.total>l.packed&&l.total?` (أقل بنسبة ${Math.round((1-l.packed/l.total)*100)}%)`:''}</span><span>${ltr(l.kind.toUpperCase())}${l.volumes>1?` · ${count(l.volumes,'part')}`:''}</span>`}
  byId('foot').innerHTML=s+`<span class="grow"></span><span>${ltr('NapZip '+APP_VERSION)}</span>`}
function drawAll(){computeRows();cur.at=Math.min(cur.at,Math.max(0,cur.rows.length-1));drawHead();drawCrumbs();drawNotes();drawBar();drawList();drawSide()}

function goto(dir,focus){cur.dir=dir;cur.q='';byId('q').value='';cur.sel.clear();byId('list').scrollTop=0;computeRows();cur.at=cur.anchor=0;
  if(focus){const i=cur.rows.findIndex((e)=>e.p===focus);if(i>=0){cur.at=cur.anchor=i;cur.sel.add(focus);byId('list').scrollTop=Math.max(0,i*ROW-120)}}drawAll()}
const goUp=()=>{if(cur.q){goto(cur.dir);return}if(!cur.dir)return;const i=cur.dir.lastIndexOf('/'),d=cur.dir;goto(i<0?'':d.slice(0,i),d)};

function setInfo(info){cur.info=info;cur.tree=info.listing?buildTree(info.listing.entries):null;
  if(!cur.tree||!cur.tree.dirs.has(cur.dir))cur.dir='';for(const p of [...cur.sel])if(!cur.tree||!cur.tree.byPath.has(p))cur.sel.delete(p)}
async function openArchive(path,focus){try{
    const info=await work.run('جارٍ الفتح','open_archive',{path});
    cur.path=info.path;cur.dir='';cur.q='';byId('q').value='';cur.sel.clear();cur.shown=null;setInfo(info);
    byId('home').hidden=true;byId('browse').hidden=false;document.title=`${info.name} - NapZip`;remember(info.path);
    if(focus){const i=focus.lastIndexOf('/');goto(i<0?'':focus.slice(0,i),focus)}else goto('');byId('list').focus({preventScroll:true});
    if(!info.listing)await unlockCurrent()}
  catch(e){if(String(e)==='notFound')forget(path);if(String(e)!=='cancelled')ui.alert('تعذر فتح الملف',`${baseName(path)}: ${errText(e)}`)}}
async function reload(){const p=cur.path;const info=await work.run('جارٍ التحديث','open_archive',{path:p});if(cur.path===p){setInfo(info);drawAll()}}
async function unlockCurrent(){const p=cur.path;if(await askPassword(p))try{await reload()}catch(e){fail(e)}}
function closeArchive(){cur.path=cur.info=cur.tree=null;cur.sel.clear();cur.shown=null;byId('browse').hidden=true;byId('side').hidden=true;byId('home').hidden=false;document.title='NapZip';drawRecent();drawFoot()}

/* ================= recent files ================= */
const recent=()=>store.get('recent',[]);
const remember=(p)=>store.set('recent',[p,...recent().filter((x)=>x!==p)].slice(0,8));
const forget=(p)=>{store.set('recent',recent().filter((x)=>x!==p));drawRecent()};
function drawRecent(){const r=recent();byId('recent').hidden=!r.length;byId('recentList').innerHTML=r.map((p)=>`<li><button data-p="${esc(p)}"><img src="img/archive.png" alt=""><b><bdi>${esc(baseName(p))}</bdi></b><small>${esc(dirName(p))}</small></button></li>`).join('')}
byId('recentList').onclick=(e)=>{const b=e.target.closest('button');if(b)openArchive(b.dataset.p)};
byId('recentClear').onclick=()=>{store.set('recent',[]);drawRecent()};

/* ================= preview ================= */
let previewN=0;
const PREVIEW_MAX=48*1024*1024;
function drawSide(){const s=byId('side');s.hidden=!cur.side||!cur.path;if(s.hidden)return;
  const one=cur.sel.size===1?cur.tree&&cur.tree.byPath.get([...cur.sel][0]):null,key=one?one.p+'|'+cur.info.locked:'#'+cur.sel.size+'|'+(cur.info.listing?1:0);if(cur.shown===key)return;cur.shown=key;const my=++previewN;
  if(!one){const n=cur.sel.size,l=cur.info.listing;let size=0;if(n)for(const p of cur.sel){const e=cur.tree.byPath.get(p);size+=e.d?e.ts||0:e.s}
    s.innerHTML=`<div class="side-b"><div class="empty">${n?ic('copy-check'):ic('eye')}<div>${n?`${count(n,'item')} · ${ltr(fmtSize(size))}`:'اختر ملفًا لمعاينته بدون فك الضغط.'}</div></div></div>${l&&l.comment&&!n?`<div class="side-f"><b>تعليق الملف</b><bdi>${esc(l.comment.slice(0,600))}</bdi></div>`:''}`;return}
  const act=one.d?'فتح المجلد':'فتح الملف';
  s.innerHTML=`<div class="side-h"><bdi>${esc(nameOf(one.p))}</bdi></div><div class="side-b" id="pv"></div><div class="side-f"><span>${one.d?count(one.n||0,'file'):ltr(fmtSize(one.s))}${one.m?` · ${ltr(one.m)}`:''}</span><button class="btn sm" id="pvOpen">${act}</button></div>`;
  byId('pvOpen').onclick=()=>openEntry(one);
  const pv=byId('pv'),say=(icon,t)=>{pv.innerHTML=`<div class="empty">${icon}<div>${t}</div></div>`};
  if(one.d){say(ic('folder'),'مجلد');return}
  if(one.r){say(ic('app-window'),one.r==='disguised'?'هذا برنامج متنكر بشكل مستند. لا تفتحه إلا إذا كنت تثق بمصدره.':'هذا الملف يشغّل برنامجًا أو أوامر، فلا تُعرض له معاينة.');return}
  if(cur.info.locked&&one.e){say(ic('lock'),'أدخل كلمة السر لمعاينة الملف.');return}
  if(['vid','aud','arc'].includes(kindOf(one.p))||/\.(docx?|xlsx?|pptx?|exe|dll|psd|heic|tiff?)$/i.test(one.p)){say(fileIcon(one),'لا توجد معاينة لهذا النوع.');return}
  if((/\.pdf$/i.test(one.p)||kindOf(one.p)==='img')&&one.s>PREVIEW_MAX){say(fileIcon(one),'الملف كبير على المعاينة.');return}
  if(!one.s){say(ic('file'),'ملف فارغ');return}
  // Moving quickly through the list should not start a read for every file.
  setTimeout(async()=>{if(my!==previewN)return;const wait=setTimeout(()=>{if(my===previewN)say(ic('loader'),'جارٍ التحضير…')},250);
    try{const r=await runJob('preview',{path:cur.path,item:one.p});clearTimeout(wait);if(my!==previewN)return;
      if(r.kind==='image'){const im=new Image();im.alt=nameOf(one.p);im.onerror=()=>say(ic('image'),'تعذر عرض الصورة.');im.src=r.data;pv.replaceChildren(im)}
      else if(r.kind==='text'){const pre=document.createElement('pre');pre.dir='auto';pre.tabIndex=0;pre.textContent=r.data+(r.cut?'\n\n…':'');pv.replaceChildren(pre)}
      else if(r.kind==='pdf')await drawPdf(pv,r.data,()=>my===previewN);
      else say(fileIcon(one),r.kind==='big'?'الملف كبير على المعاينة.':'لا توجد معاينة لهذا النوع.')}
    catch(e){clearTimeout(wait);if(my===previewN)say(isPw(e)?ic('lock'):ic('circle-alert'),isPw(e)?'أدخل كلمة السر لمعاينة الملف.':esc(errText(e)))}},160)}
let pdfLib=null;
async function drawPdf(box,b64,alive){if(!pdfLib){pdfLib=await import('../vendor/pdf/pdf.min.mjs');pdfLib.GlobalWorkerOptions.workerSrc=new URL('vendor/pdf/pdf.worker.min.mjs',location.href).href}
  const base=new URL('vendor/pdf/',location.href).href,data=Uint8Array.from(atob(b64),(c)=>c.charCodeAt(0));let doc;
  const task=pdfLib.getDocument({data,standardFontDataUrl:base+'standard_fonts/',wasmUrl:base+'wasm/'});
  try{doc=await task.promise}catch(e){if(alive())box.innerHTML=`<div class="empty">${ic('file-text')}<div>${e&&e.name==='PasswordException'?'ملف PDF محمي بكلمة سر خاصة به.':'تعذر عرض ملف PDF.'}</div></div>`;return}
  try{if(!alive())return;box.replaceChildren();const n=Math.min(doc.numPages,15);
    for(let i=1;i<=n&&alive();i++){const pg=await doc.getPage(i),v1=pg.getViewport({scale:1}),v=pg.getViewport({scale:Math.min(3,box.clientWidth*devicePixelRatio/v1.width)});
      const c=document.createElement('canvas');c.width=v.width;c.height=v.height;c.setAttribute('aria-label',`صفحة ${i}`);await pg.render({canvas:c,viewport:v}).promise;if(alive())box.appendChild(c)}
    if(alive()&&doc.numPages>n){const p=document.createElement('p');p.className='muted';p.style.textAlign='center';p.textContent=`أول ${n} صفحة من ${doc.numPages}`;box.appendChild(p)}}
  finally{task.destroy()}}

/* ================= actions on files ================= */
async function openEntry(e){if(!e)return;if(e.d){goto(e.p);return}
  const p=cur.path;let ok=false;
  if(e.r){ok=await ui.confirm('تشغيل ملف',e.r==='disguised'?`"${nameOf(e.p)}" برنامج متنكر بشكل مستند، وهذا أسلوب معروف للفيروسات. الأفضل عدم فتحه.`:`"${nameOf(e.p)}" سيشغّل برنامجًا أو أوامر على جهازك. افتحه فقط إذا كنت تثق بمصدره.`,'تشغيل',e.r==='disguised'?'':'primary');if(!ok)return}
  const go=(confirmed)=>withPassword(p,()=>work.run('جارٍ فتح الملف','open_item',{path:p,item:e.p,confirmed}));
  try{await go(ok)}catch(x){if(String(x)==='confirm'){if(await ui.confirm('تشغيل ملف',`"${nameOf(e.p)}" قد يشغّل أوامر على جهازك. افتحه فقط إذا كنت تثق بمصدره.`,'تشغيل'))go(true).catch(fail)}else fail(x)}
  if(cur.path===p&&cur.info.locked)reload().catch(()=>{})}
const selected=()=>[...cur.sel];
function afterExtract(r){const where=r.select||r.folder;if(store.get('openAfter',true))invoke('reveal',{path:where}).catch(()=>{});
  if(r.warnings.length)ui.alert('اكتمل الفك مع ملاحظات',r.warnings.slice(0,6).join('\n'));
  else ui.toast(`تم فك ${count(r.files,'file')}`,'success',{text:'فتح المجلد',fn:()=>invoke('reveal',{path:where}).catch(fail)})}
async function doExtract(o={}){const path=cur.path,items=o.items||selected();
  const args={path,dest:o.dest||null,mode:o.mode||'smart',conflict:o.conflict||'rename',items,base:items.length&&!cur.q?cur.dir:'',recycle:!!o.recycle};
  try{const r=await withPassword(path,()=>work.run('جارٍ فك الضغط','extract',args));afterExtract(r);
    if(args.recycle&&!items.length&&!r.warnings.length){forget(path);if(cur.path===path)closeArchive()}else if(cur.path===path&&cur.info.locked)await reload()}catch(e){fail(e)}}
async function doTest(){const path=cur.path;try{await withPassword(path,()=>work.run('جارٍ الفحص','test_archive',{path}));ui.toast('الملف سليم، وكل محتوياته قابلة للفك.','success');if(cur.path===path&&cur.info.locked)await reload()}
  catch(e){if(String(e)!=='cancelled')ui.alert('نتيجة الفحص',errText(e))}}
async function edit(title,cmd,args,done){const path=cur.path;try{const r=await withPassword(path,()=>work.run(title,cmd,{path,...args}));if(cur.path===path){cur.shown=null;await reload()}if(done)done(r)}catch(e){fail(e)}}
async function doDelete(){const items=selected();if(!items.length||!cur.info.listing.editable)return;
  if(await ui.confirm('حذف من الملف المضغوط',items.length===1?`سيُحذف "${nameOf(items[0])}" من الملف المضغوط نهائيًا.`:`سيُحذف ${count(items.length,'item')} من الملف المضغوط نهائيًا.`,'حذف'))edit('جارٍ الحذف','delete_items',{items},()=>{cur.sel.clear();drawAll();ui.toast('تم الحذف','success')})}
/* Renaming happens on the row itself: Enter or a click elsewhere saves, Escape cancels.
   The field sits beside the rows, so redrawing them while scrolling doesn't lose it. */
let ren=null;
function doRename(){const [p]=selected();if(ren||cur.sel.size!==1||!cur.info.listing||!cur.info.listing.editable)return;
  const i=cur.rows.findIndex((e)=>e.p===p),l=byId('list'),y=i*ROW;if(i<0)return;
  if(work.busy){ui.toast('توجد عملية جارية. انتظر حتى تنتهي أو ألغها.');return}
  if(y<l.scrollTop)l.scrollTop=y;else if(y+ROW>l.scrollTop+l.clientHeight-14)l.scrollTop=y+ROW-l.clientHeight+14;
  const old=nameOf(p),dot=old.lastIndexOf('.'),el=document.createElement('input');
  el.id='rn';el.className='inp rn';el.dir='auto';el.value=old;el.spellcheck=false;el.autocomplete='off';el.setAttribute('aria-label','الاسم الجديد');
  ren={p,el};cur.at=cur.anchor=i;drawList();byId('vpad').appendChild(el);placeRename();
  el.focus({preventScroll:true});el.setSelectionRange(0,dot>0&&!cur.tree.byPath.get(p).d?dot:old.length);
  el.onkeydown=(e)=>{if(e.isComposing)return;if(e.key==='Enter'||e.key==='Escape'){e.preventDefault();endRename(e.key==='Enter');byId('list').focus({preventScroll:true})}};
  // Switching to another window also blurs the field, but the typing is not finished.
  el.onblur=()=>{if(document.hasFocus())endRename(true)}}
function placeRename(){const i=cur.rows.findIndex((e)=>e.p===ren.p);if(i<0)return endRename(false);
  const nm=$(`#vpad .rw[data-i="${i}"] .nm`);ren.el.style.top=i*ROW+3+'px';if(!nm)return;
  const start=byId('vpad').getBoundingClientRect().right-$('bdi',nm).getBoundingClientRect().right-9;
  ren.el.style.insetInlineStart=start+'px';ren.el.style.width=$('bdi',nm).getBoundingClientRect().right+9-nm.getBoundingClientRect().left+'px'}
function endRename(save){if(!ren)return;const {p,el}=ren,v=el.value.trim();ren=null;el.remove();if(!save||!v||v===nameOf(p))return;
  edit('جارٍ إعادة التسمية','rename_item',{item:p,name:v},(np)=>{if(cur.sel.size)return;// something else was picked meanwhile
    cur.sel.add(np);computeRows();const i=cur.rows.findIndex((e)=>e.p===np);if(i>=0)cur.at=cur.anchor=i;drawAll()})}
async function doAdd(sources){if(!cur.info.listing||!cur.info.listing.editable){ui.toast(ERR.readOnly);return}
  if(!sources)sources=await invoke('pick_files',{title:'اختر ملفات لإضافتها',archives:false});if(!sources.length)return;const folder=cur.dir;
  const names=new Set((cur.tree.dirs.get(folder)||[]).map((e)=>nameOf(e.p).toLowerCase())),same=sources.filter((s)=>names.has(baseName(s).toLowerCase()));
  if(same.length&&!await ui.confirm('ملفات بالاسم نفسه',same.length===1?`"${baseName(same[0])}" موجود داخل الملف المضغوط. هل تستبدله؟`:`${count(same.length,'item')} موجودة داخل الملف المضغوط. هل تستبدلها؟`,'استبدال'))return;
  edit('جارٍ الإضافة','add_files',{folder,sources},()=>ui.toast('تمت الإضافة','success'))}

/* ================= selection, mouse and keyboard ================= */
function pick(i,e={}){const r=cur.rows[i];if(!r)return;
  if(e.shiftKey){const [a,b]=[Math.min(cur.anchor,i),Math.max(cur.anchor,i)];if(!e.ctrlKey)cur.sel.clear();for(let j=a;j<=b;j++)cur.sel.add(cur.rows[j].p)}
  else if(e.ctrlKey){cur.sel.has(r.p)?cur.sel.delete(r.p):cur.sel.add(r.p);cur.anchor=i}
  else{cur.sel=new Set([r.p]);cur.anchor=i}
  cur.at=i;markRows();drawBar();drawSide()}
const rowAt=(e)=>{const r=e.target.closest('.rw');return r?+r.dataset.i:-1};
byId('list').addEventListener('scroll',()=>requestAnimationFrame(drawList),{passive:true});
new ResizeObserver(()=>{if(cur.path)drawList()}).observe(byId('list'));
byId('list').addEventListener('mousedown',(e)=>{const i=rowAt(e);if(i<0){if(e.target===byId('list')||e.target===byId('vpad')){cur.sel.clear();markRows();drawBar();drawSide()}return}
  if(e.button===2){if(!cur.sel.has(cur.rows[i].p))pick(i)}
  else if(e.button===0){again=e.detail===1&&!e.ctrlKey&&!e.shiftKey&&cur.sel.size===1&&cur.sel.has(cur.rows[i].p)&&!!e.target.closest('.nm')&&performance.now()-backAt>300;pick(i,e)}});
/* One click on the name of the file already selected renames it, as in File Explorer. It waits, in case the click
   starts a double-click, and the click that only brings the window back to the front doesn't count. */
let again=false,backAt=-1e4,renT=0;
window.addEventListener('focus',()=>{backAt=performance.now()});
for(const n of ['mousedown','keydown'])document.addEventListener(n,()=>clearTimeout(renT),true);
byId('list').addEventListener('click',(e)=>{const i=rowAt(e);if(!again||i<0||e.detail!==1)return;again=false;const p=cur.rows[i].p;
  renT=setTimeout(()=>{if(cur.path&&cur.sel.size===1&&cur.sel.has(p)&&byId('modal').hidden&&!work.busy)doRename()},500)});
byId('list').addEventListener('dblclick',(e)=>{const i=rowAt(e);if(i>=0)openEntry(cur.rows[i])});
byId('list').addEventListener('contextmenu',(e)=>{e.preventDefault();rowAt(e)>=0?ctxMenu(e.clientX,e.clientY):closeCtx()});
byId('list').addEventListener('keydown',(e)=>{if(e.target.id==='rn')return;const n=cur.rows.length;if(!n&&e.key!=='Backspace')return;const page=Math.max(1,Math.floor(byId('list').clientHeight/ROW)-1);
  const to={ArrowDown:cur.at+1,ArrowUp:cur.at-1,PageDown:cur.at+page,PageUp:cur.at-page,Home:0,End:n-1}[e.key];
  if(to!=null){e.preventDefault();const i=Math.max(0,Math.min(n-1,cur.sel.size?to:cur.at)),l=byId('list'),y=i*ROW;if(y<l.scrollTop)l.scrollTop=y;else if(y+ROW>l.scrollTop+l.clientHeight-14)l.scrollTop=y+ROW-l.clientHeight+14;pick(i,{shiftKey:e.shiftKey})}
  else if(e.key==='Enter'){e.preventDefault();openEntry(cur.rows[cur.at])}
  else if(e.key==='Backspace'){e.preventDefault();goUp()}
  else if(e.key===' '){e.preventDefault();pick(cur.at,{ctrlKey:true})}
  else if(e.key==='ContextMenu'||(e.shiftKey&&e.key==='F10')){e.preventDefault();const r=$('.rw.cur'),b=r&&r.getBoundingClientRect();if(b)ctxMenu(b.right-60,b.bottom)}
  else if(e.key.length===1&&!e.ctrlKey&&!e.altKey){const c=fold(e.key);for(let k=1;k<=n;k++){const i=(cur.at+k)%n;if(fold(nameOf(cur.rows[i].p)).startsWith(c)){byId('list').scrollTop=Math.max(0,i*ROW-120);pick(i);break}}}});
byId('lhead').onclick=(e)=>{const b=e.target.closest('button');if(!b)return;const k=b.dataset.s;cur.sort=[k,cur.sort[0]===k?-cur.sort[1]:k==='n'?1:-1];store.set('sort',cur.sort);computeRows();drawHead();drawList()};
byId('crumbs').onclick=(e)=>{const b=e.target.closest('button');if(b)goto(b.dataset.p)};
byId('notes').onclick=(e)=>{const a=e.target.dataset.a;if(a==='unlock')unlockCurrent();else if(a==='risk'){const f=cur.info.listing.entries.find((x)=>x.r==='disguised');const i=f.p.lastIndexOf('/');goto(i<0?'':f.p.slice(0,i),f.p)}};
let qT=0;byId('q').addEventListener('input',()=>{clearTimeout(qT);qT=setTimeout(()=>{cur.q=byId('q').value.trim();cur.sel.clear();cur.at=0;byId('list').scrollTop=0;drawAll()},120)});
byId('bUp').onclick=goUp;byId('bClose').onclick=closeArchive;byId('bTest').onclick=doTest;byId('bDelete').onclick=doDelete;byId('bRename').onclick=doRename;byId('bAdd').onclick=()=>doAdd();byId('bExtract').onclick=()=>doExtract(store.get('extract',{}).mode?{mode:store.get('extract').mode}:{});
byId('bSide').onclick=()=>{cur.side=!cur.side;store.set('side',cur.side);cur.shown=null;drawBar();drawSide()};

/* ================= right-click menu ================= */
function closeCtx(){byId('ctx').hidden=true}
function ctxMenu(x,y){const n=cur.sel.size,ed=cur.info.listing.editable,one=n===1?cur.tree.byPath.get(selected()[0]):null,m=byId('ctx');
  const it=[one&&[one.d?ic('folder-open'):ic('external-link'),one.d?'فتح المجلد':'فتح الملف',()=>openEntry(one)],[ic('package-open'),n>1?`فك المحدد (${n})`:'فك هذا العنصر',()=>doExtract()],[ic('folder-input'),'فك إلى…',()=>extractDialog()],
    ed&&'-',ed&&one&&[ic('text-cursor-input'),'إعادة تسمية',doRename],ed&&[ic('trash-2'),'حذف',doDelete]].filter(Boolean);
  m.innerHTML=it.map((a,i)=>a==='-'?'<hr>':`<button role="menuitem" data-i="${i}">${a[0]}${a[1]}</button>`).join('');m.hidden=false;
  const r=m.getBoundingClientRect();m.style.left=Math.max(6,Math.min(x-r.width,innerWidth-r.width-6))+'px';m.style.top=Math.max(6,Math.min(y,innerHeight-r.height-6))+'px';
  m.onclick=(e)=>{const b=e.target.closest('button');if(!b)return;closeCtx();it[+b.dataset.i][2]()};$('button',m).focus()}
document.addEventListener('mousedown',(e)=>{if(!e.target.closest('#ctx'))closeCtx()});
byId('ctx').addEventListener('keydown',(e)=>{const bs=$$('#ctx button'),i=bs.indexOf(document.activeElement);e.stopPropagation();
  if(e.key==='Escape'||e.key==='Tab'){e.preventDefault();closeCtx();byId('list').focus()}else if(e.key==='ArrowDown'||e.key==='ArrowUp'){e.preventDefault();bs[(i+(e.key==='ArrowDown'?1:-1)+bs.length)%bs.length].focus()}});
