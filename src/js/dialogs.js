/* NapZip — compress, extract options, many files, search, settings */
'use strict';
const seg=(id,opts,val)=>`<div class="segx" id="${id}" role="radiogroup">${opts.map(([v,t])=>`<button type="button" role="radio" data-v="${v}" aria-checked="${String(v)===String(val)}" class="${String(v)===String(val)?'on':''}">${t}</button>`).join('')}</div>`;
const onSeg=(id,fn)=>{byId(id).onclick=(e)=>{const b=e.target.closest('button');if(!b)return;$$('button',byId(id)).forEach((x)=>{x.classList.toggle('on',x===b);x.setAttribute('aria-checked',x===b)});fn(b.dataset.v)}};
const pickFolder=async(start,title='اختر المجلد')=>(await invoke('pick_folders',{title,start:start||null,many:false}))[0]||null;
const FORMATS=[['zip','ZIP'],['7z','7Z'],['tar.gz','GZ'],['tar','TAR']];
const FORMAT_HINT={zip:'يفتح على كل الأجهزة بدون برامج.','7z':'أصغر حجمًا، ويقدر يخفي أسماء الملفات. يحتاج برنامجًا لفتحه على بعض الأجهزة.','tar.gz':'شائع في لينكس والمواقع (tar.gz).',tar:'يجمع الملفات بدون ضغط.'};
const LEVELS=[[0,'بدون ضغط'],[1,'سريع'],[5,'عادي'],[9,'أصغر حجم']];
const SPLITS=[[0,'بدون تقسيم'],[18,'يناسب الإيميل (18 ميجا)'],[100,'100 ميجا'],[1900,'يناسب واتساب (1.9 جيجا)'],[4000,'يناسب الفلاش FAT32 (3.9 جيجا)'],[-1,'حجم آخر…']];
const today=()=>{const d=new Date();return `${d.getFullYear()}-${String(d.getMonth()+1).padStart(2,'0')}-${String(d.getDate()).padStart(2,'0')}`};
function strongPassword(){const a='abcdefghijkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789',r=[];while(r.length<16){const x=crypto.getRandomValues(new Uint8Array(1))[0];if(x<a.length*4)r.push(a[x%a.length])}return r.join('').replace(/(.{4})(?=.)/g,'$1-')}

/* ================= compress ================= */
const BASIC={format:'zip',level:5,split:0,custom:50,hide:false,verify:true,recycle:false,each:false,date:false};
async function compressDialog(paths){if(!paths||!paths.length)return;
  let info;try{info=await invoke('sources_info',{paths})}catch(e){return fail(e)}
  const o={...BASIC,...store.get('compress',{}),each:false,recycle:false};let folder=info.folder;const many=paths.length>1;
  const templates=()=>store.get('templates',[]);
  const tplOptions=()=>`<option value="">اختر قالبًا…</option>${templates().map((t,i)=>`<option value="${i}">${esc(t.name)}</option>`).join('')}`;
  const sync=()=>{const enc=['zip','7z'].includes(o.format);byId('cHint').textContent=FORMAT_HINT[o.format];byId('cPwBox').hidden=!enc;byId('cHideW').hidden=o.format!=='7z';byId('cLevelW').hidden=o.format==='tar';byId('cCustomW').hidden=+o.split!==-1;
    byId('cNameW').hidden=o.each;byId('cDir').innerHTML=pathHtml(folder);byId('cExt').textContent='.'+o.format};
  const load=()=>{for(const [id,v] of [['cFmt',o.format],['cLevel',o.level]])$$('button',byId(id)).forEach((b)=>{const on=b.dataset.v===String(v);b.classList.toggle('on',on);b.setAttribute('aria-checked',on)});
    byId('cSplit').value=o.split;byId('cCustom').value=o.custom;for(const [id,k] of [['cHide','hide'],['cVerify','verify'],['cRecycle','recycle'],['cDate','date']])byId(id).checked=!!o[k];sync()};
  const read=()=>{o.split=+byId('cSplit').value;o.custom=Math.max(1,Math.min(1e6,+byId('cCustom').value||50));o.hide=byId('cHide').checked;o.verify=byId('cVerify').checked;o.recycle=byId('cRecycle').checked;o.date=byId('cDate').checked;if(many)o.each=byId('cEach').checked};
  await ui.modal({title:'ضغط الملفات',wide:true,dirty:()=>byId('cPw').value!==''||byId('cName').value!==info.name,html:`<div class="form">
    <div class="row muted"><span>${paths.length===1?`<bdi>${esc(baseName(paths[0]))}</bdi>`:count(paths.length,'item')} · ${ltr(fmtSize(info.size))}</span><span class="grow"></span>
      <select id="cTpl" class="inp" style="width:auto;height:34px" aria-label="القوالب">${tplOptions()}</select><button class="btn sm" id="cTplSave" title="حفظ الخيارات الحالية كقالب">حفظ كقالب</button><button class="icon-btn sm" id="cTplDel" title="حذف القالب المختار" aria-label="حذف القالب المختار"><span data-ic="trash-2"></span></button></div>
    <div class="two"><div class="f" id="cNameW"><label for="cName">اسم الملف</label><div class="withb" dir="ltr"><input id="cName" class="inp" dir="auto" value="${esc(info.name)}" spellcheck="false"><span class="muted" id="cExt" style="align-self:center"></span></div></div>
      <div class="f"><span class="lbl">مكان الحفظ</span><div class="dirp"><code id="cDir"></code><button class="btn sm" id="cPick">تغيير</button></div></div></div>
    <div class="f"><span class="lbl">الصيغة</span>${seg('cFmt',FORMATS,o.format)}<small id="cHint"></small></div>
    <div class="two"><div class="f" id="cLevelW"><span class="lbl">مستوى الضغط</span>${seg('cLevel',LEVELS,o.level)}</div>
      <div class="f"><label for="cSplit">تقسيم الملف</label><select id="cSplit" class="inp">${SPLITS.map(([v,t])=>`<option value="${v}">${t}</option>`).join('')}</select>
        <div class="withb" id="cCustomW"><input id="cCustom" class="inp" type="number" min="1" max="1000000" aria-label="حجم الجزء بالميجا"><span class="muted" style="align-self:center">ميجا لكل جزء</span></div></div></div>
    <div class="fbox" id="cPwBox"><div class="f"><label for="cPw">كلمة السر (اختيارية)</label><div class="withb"><input id="cPw" class="inp" type="password" autocomplete="new-password" dir="auto"><button class="icon-btn" id="cEye" title="إظهار" aria-label="إظهار كلمة السر"><span data-ic="eye"></span></button><button class="btn" id="cGen">توليد</button></div>
      <small>تشفير AES-256. إذا نُسيت كلمة السر فلا يمكن استرجاع الملفات.</small></div>
      <label class="ck" id="cHideW"><input type="checkbox" id="cHide"><span>إخفاء أسماء الملفات أيضًا</span></label></div>
    <div class="two">${many?'<label class="ck"><input type="checkbox" id="cEach"><span>ملف مضغوط لكل عنصر</span></label>':''}
      <label class="ck"><input type="checkbox" id="cDate"><span>إضافة تاريخ اليوم للاسم</span></label>
      <label class="ck"><input type="checkbox" id="cVerify"><span>فحص الملف بعد إنشائه</span></label>
      <label class="ck"><input type="checkbox" id="cRecycle"><span>نقل الأصل إلى سلة المحذوفات</span></label></div>
    <div class="msg" id="cMsg" hidden></div></div>`,
    buttons:[{text:'ضغط',cls:'primary',fn:(done)=>{read();const pw=byId('cPwBox').hidden?'':byId('cPw').value,name=byId('cName').value.trim(),msg=byId('cMsg');
      const bad=(t,el)=>{msg.textContent=t;msg.hidden=false;if(el)el.focus();msg.scrollIntoView({block:'nearest'})};
      if(!o.each&&!name)return bad('اكتب اسم الملف.',byId('cName'));
      if(pw&&o.format==='zip'&&!/^[\x20-\x7e]*$/.test(pw))return bad(ERR.passwordChars,byId('cPw'));
      const {each,recycle,...keep}=o;store.set('compress',keep);done(true);doCompress(paths,{...o,name,folder,pw})}},{text:'إلغاء',cls:'ghost',value:null}],
    onOpen:()=>{load();onSeg('cFmt',(v)=>{read();o.format=v;sync()});onSeg('cLevel',(v)=>{o.level=+v});
      for(const id of ['cSplit','cHide','cVerify','cRecycle','cDate',many&&'cEach'].filter(Boolean))byId(id).onchange=()=>{read();sync()};
      byId('cPick').onclick=async()=>{const f=await pickFolder(folder);if(f){folder=f;sync()}};byId('cEye').onclick=()=>eye('cPw');byId('cGen').onclick=()=>{byId('cPw').value=strongPassword();byId('cPw').type='text';byId('cPw').select()};
      byId('cTpl').onchange=()=>{const t=templates()[byId('cTpl').value];if(t){Object.assign(o,BASIC,t.o,{each:many&&o.each});if(t.folder)folder=t.folder;load()}};
      byId('cTplDel').onclick=()=>{const i=byId('cTpl').value;if(i==='')return;store.set('templates',templates().filter((_,j)=>j!==+i));byId('cTpl').innerHTML=tplOptions()};
      byId('cTplSave').onclick=()=>{read();const {each,...keep}=o,l=templates(),f=FORMATS.find((x)=>x[0]===o.format)[1],s=SPLITS.find((x)=>x[0]===o.split);
        let n=[f,LEVELS.find((x)=>x[0]===o.level)[1],o.split===-1?`${o.custom} ميجا`:o.split?s[1]:'',baseName(folder)].filter(Boolean).join(' · ');
        const at=l.findIndex((t)=>t.name===n);const t={name:n,o:keep,folder};if(at>=0)l[at]=t;else l.push(t);store.set('templates',l.slice(-20));byId('cTpl').innerHTML=tplOptions();byId('cTpl').value=at>=0?at:Math.min(l.length,20)-1;ui.toast('حُفظ القالب. كلمة السر لا تُحفظ معه.','success')};
      byId('cName').select()}})}
async function doCompress(paths,o){const jobs=o.each?paths.map((p)=>[p]):[paths],made=[];let skipped=[],kept=false;
  try{for(const [i,sources] of jobs.entries()){let name=o.name;if(o.each)name=(await invoke('sources_info',{paths:sources})).name;if(o.date)name+=' '+today();
      let dest=await invoke('archive_path',{folder:o.folder,name,ext:o.format,free:o.each});const volume=(o.split===-1?o.custom:o.split)*1024*1024;
      const opts={sources,dest,format:o.format,level:o.level,password:o.pw||null,hideNames:o.hide,volume,verify:o.verify,overwrite:false};
      const run=()=>work.run(jobs.length>1?`جارٍ الضغط (${i+1} من ${jobs.length})`:'جارٍ الضغط','compress',{opts,recycle:o.recycle});let r;
      try{r=await run()}catch(e){if(String(e)!=='exists')throw e;
        const c=await ui.modal({title:'يوجد ملف بالاسم نفسه',html:`<p style="margin:0"><bdi>${esc(baseName(dest))}</bdi> موجود في المجلد. إذا استبدلته فسينتقل القديم إلى سلة المحذوفات، إلا على أقراص الشبكة فيُحذف.</p>`,buttons:[{text:'الاحتفاظ بالاثنين',cls:'primary',value:'keep'},{text:'استبدال القديم',value:'over'},{text:'إلغاء',cls:'ghost',value:null}]});
        if(!c)return;if(c==='keep')opts.dest=await invoke('archive_path',{folder:o.folder,name,ext:o.format,free:true});else opts.overwrite=true;r=await run()}
      made.push(r);kept=kept||r.kept;skipped=skipped.concat(r.skipped);await changed(r.file)}
    const size=made.reduce((a,r)=>a+r.size,0),src=made.reduce((a,r)=>a+r.sourceSize,0),parts=made.length===1?made[0].parts:1;
    if(kept)saidKept();if(skipped.length)ui.alert('اكتمل الضغط، لكن بعض الملفات لم تُضف',skipped.slice(0,6).join('\n'));
    ui.toast(`تم الضغط: ${fmtSize(src)} ← ${fmtSize(size)}${parts>1?` في ${count(parts,'part')}`:''}`,'success',{text:'عرض الملف',fn:()=>invoke('reveal',{path:made[0].file}).catch(fail)},9000)}
  catch(e){fail(e)}}
async function newArchive(folder){const p=folder?await invoke('pick_folders',{title:'اختر مجلدات لضغطها',start:null,many:true}):await invoke('pick_files',{title:'اختر ملفات لضغطها',archives:false});if(p.length)compressDialog(p)}

/* ================= extract options ================= */
const MODES=[['smart','ذكي'],['folder','مجلد باسم الملف'],['here','مباشرة في المكان']];
const MODE_HINT={smart:'ينشئ مجلدًا فقط إذا كانت الملفات ستتبعثر.',folder:'مجلد جديد دائمًا، بدون مجلد داخل مجلد.',here:'كل الملفات في المكان المختار كما هي.'};
async function extractDialog(){const e={mode:'smart',conflict:'rename',...store.get('extract',{})},beside=dirName(cur.path);let dest=beside;const n=cur.sel.size;
  await ui.modal({title:n?`فك المحدد (${n})`:'خيارات فك الضغط',html:`<div class="form">
    <div class="f"><span class="lbl">فك إلى</span><div class="dirp"><code id="xDir">${pathHtml(dest)}</code><button class="btn sm" id="xPick">تغيير</button></div></div>
    ${n?'':`<div class="f"><span class="lbl">المجلد</span>${seg('xMode',MODES,e.mode)}<small id="xHint">${MODE_HINT[e.mode]}</small></div>`}
    <div class="f"><span class="lbl">إذا وُجد ملف بالاسم نفسه</span>${seg('xConf',[['rename','الاحتفاظ بالاثنين'],['overwrite','استبدال'],['skip','تخطي']],e.conflict)}</div>
    <label class="ck"><input type="checkbox" id="xOpen" ${store.get('openAfter',true)?'checked':''}><span>فتح المجلد بعد الانتهاء</span></label>
    ${n?'':'<label class="ck"><input type="checkbox" id="xRec"><span>نقل الملف المضغوط إلى سلة المحذوفات بعد نجاح الفك</span></label>'}</div>`,
    buttons:[{text:'فك الضغط',cls:'primary',fn:(done)=>{const recycle=!n&&byId('xRec').checked;store.set('extract',e);store.set('openAfter',byId('xOpen').checked);done(true);doExtract({...e,dest,recycle})}},{text:'إلغاء',cls:'ghost',value:null}],
    onOpen:()=>{if(!n)onSeg('xMode',(v)=>{e.mode=v;byId('xHint').textContent=MODE_HINT[v]});onSeg('xConf',(v)=>{e.conflict=v});byId('xPick').onclick=async()=>{const f=await pickFolder(dest);if(f){dest=f;byId('xDir').innerHTML=pathHtml(f)}}}})}

/* ================= convert one ================= */
async function convertDialog(path){const o={format:/\.zip$/i.test(path)?'7z':'zip',level:5};
  const go=await ui.modal({title:'تحويل الصيغة',dirty:()=>byId('vPw').value!=='',html:`<div class="form"><div class="muted"><bdi>${esc(baseName(path))}</bdi></div>
    <div class="f"><span class="lbl">إلى</span>${seg('vFmt',FORMATS,o.format)}<small id="vHint">${FORMAT_HINT[o.format]}</small></div>
    <div class="f"><span class="lbl">مستوى الضغط</span>${seg('vLevel',LEVELS,o.level)}</div>
    <div class="f" id="vPwW"><label for="vPw">كلمة سر للملف الجديد (اختيارية)</label><input id="vPw" class="inp" type="password" autocomplete="new-password" dir="auto"></div><small class="muted">الملف الأصلي يبقى كما هو.</small><div class="msg" id="vMsg" hidden></div></div>`,
    buttons:[{text:'تحويل',cls:'primary',fn:(d)=>{o.pw=byId('vPwW').hidden?'':byId('vPw').value;if(o.pw&&o.format==='zip'&&!/^[\x20-\x7e]*$/.test(o.pw)){byId('vMsg').textContent=ERR.passwordChars;byId('vMsg').hidden=false;return}d(true)}},{text:'إلغاء',cls:'ghost',value:null}],
    onOpen:()=>{onSeg('vFmt',(v)=>{o.format=v;byId('vHint').textContent=FORMAT_HINT[v];byId('vPwW').hidden=!['zip','7z'].includes(v)});onSeg('vLevel',(v)=>{o.level=+v})}});
  if(!go)return;try{const r=await convertOne(path,o,(a)=>work.run('جارٍ التحويل','convert',a));ui.toast(`تم التحويل: ${baseName(r.file)}`,'success',{text:'فتح الملف',fn:()=>openArchive(r.file)},9000)}catch(e){fail(e)}}
async function convertOne(path,o,run){const stem=(cur.path===path&&cur.info.stem)||baseName(path).replace(/\.(part\d+\.rar|tar\.\w+|\w+\.001|\w+)$/i,'');
  const dest=await invoke('archive_path',{folder:o.folder||dirName(path),name:stem,ext:o.format,free:true});
  return withPassword(path,()=>run({path,opts:{sources:[],dest,format:o.format,level:o.level,password:o.pw||null,verify:true}}))}

/* ================= many archives ================= */
async function batchDialog(paths,op='extract'){let list=(paths||[]).map((p)=>({p,st:'',cls:''})),dest=null,running=false,stop=false,jobId=null;const o={mode:'smart',format:'zip'};
  const OPS={extract:'فك الضغط',convert:'تحويل',test:'فحص'};
  const draw=()=>{if(!byId('bList'))return;byId('bList').innerHTML=list.length?list.map((x,i)=>`<li>${x.cls==='ok'?ic('check'):x.cls==='no'?ic('circle-alert'):ic('file-archive')}<bdi title="${esc(x.p)}">${esc(baseName(x.p))}</bdi><span class="st ${x.cls}">${esc(x.st)}</span>${running?'':`<button class="mini" data-x="${i}" title="إزالة" aria-label="إزالة">${ic('x')}</button>`}</li>`).join(''):`<li class="muted">أضف ملفات أو مجلدًا كاملًا.</li>`;
    byId('bN').textContent=list.length?count(list.length,'file'):'';byId('bExOpts').hidden=op!=='extract';byId('bCvOpts').hidden=op!=='convert';byId('bDestW').hidden=op==='test';byId('bDest').innerHTML=dest?pathHtml(dest):'بجانب كل ملف';byId('bDest').style.direction=dest?'ltr':'rtl';
    const go=byId('bGo');go.textContent=running?'إيقاف':OPS[op];go.disabled=!running&&!list.length;$$('#bForm button:not(.mini),#bForm input').forEach((b)=>{b.disabled=running})};
  const add=async(p)=>{const have=new Set(list.map((x)=>x.p));for(const f of await invoke('find_archives',{paths:p}))if(!have.has(f))list.push({p:f,st:'',cls:''});draw()};
  const run=async()=>{if(work.busy){ui.toast('توجد عملية جارية. انتظر حتى تنتهي.');return}work.busy=true;running=true;stop=false;const recycle=op==='extract'&&byId('bRec').checked;const locked=[];list.forEach((x)=>{x.st='';x.cls=''});draw();
    const one=(x)=>{const watch=(p)=>{x.st=p==null?'جارٍ العمل…':p+'%';const el=$$('#bList li')[list.indexOf(x)];if(el)$('.st',el).textContent=x.st},id=(v)=>{jobId=v};
      if(op==='extract')return runJob('extract',{path:x.p,dest,mode:o.mode,conflict:'rename',items:[],base:'',recycle},watch,id);
      if(op==='test')return runJob('test_archive',{path:x.p},watch,id);
      return invoke('archive_path',{folder:dest||dirName(x.p),name:baseName(x.p).replace(/\.(part\d+\.rar|tar\.\w+|\w+\.001|\w+)$/i,''),ext:o.format,free:true}).then((d)=>runJob('convert',{path:x.p,opts:{sources:[],dest:d,format:o.format,level:5,verify:true}},watch,id))};
    for(const x of list){if(stop)break;x.st='جارٍ العمل…';draw();try{const r=await one(x);x.cls='ok';x.st=op==='test'?'سليم':op==='convert'?fmtSize(r.size):r.warnings.length?'تم مع ملاحظات':r.kept?'تم، وبقي الأصل في مكانه':'تم'}
      catch(e){x.cls='no';x.st=String(e)==='cancelled'?'أُلغي':errText(e);if(isPw(e)){locked.push(x);x.st='يحتاج كلمة سر'}}draw()}
    running=false;work.busy=false;jobId=null;draw();
    // Passwords are asked for at the end, so one locked file does not hold up the rest.
    if(!stop&&locked.length&&byId('bList')){const b=byId('bPw');b.hidden=false;b.onclick=async()=>{const rest=list;let any=false;for(const x of locked)if(await askPassword(x.p))any=true;const left=any?rest.filter((x)=>x.cls!=='ok').map((x)=>x.p):rest.map((x)=>x.p);batchDialog(left,op)}}};
  await ui.modal({title:'عدة ملفات معًا',wide:true,lock:()=>running,html:`<div class="form" id="bForm"><div class="row">${seg('bOp',Object.entries(OPS),op)}<span class="grow"></span><span class="muted" id="bN"></span></div>
    <ul class="blist" id="bList"></ul><div class="row"><button class="btn sm" id="bFiles">إضافة ملفات</button><button class="btn sm" id="bDir">إضافة مجلد</button><button class="btn sm primary" id="bPw" hidden>إدخال كلمات السر</button></div>
    <div class="f" id="bDestW"><span class="lbl">مكان الحفظ</span><div class="dirp"><code id="bDest"></code><button class="btn sm" id="bBeside">بجانب كل ملف</button><button class="btn sm" id="bPick">مجلد واحد</button></div></div>
    <div class="form" id="bExOpts"><div class="f"><span class="lbl">المجلد</span>${seg('bMode',MODES,o.mode)}</div><label class="ck"><input type="checkbox" id="bRec"><span>نقل كل ملف مضغوط إلى سلة المحذوفات بعد نجاح فكه</span></label></div>
    <div class="f" id="bCvOpts"><span class="lbl">إلى صيغة</span>${seg('bFmt',FORMATS,o.format)}</div></div>`,
    buttons:[{text:'',cls:'primary',id:'bGo',fn:()=>{if(running){stop=true;byId('bGo').disabled=true;if(jobId)invoke('cancel_job',{id:jobId})}else{byId('bPw').hidden=true;run()}}},{text:'إغلاق',cls:'ghost',fn:(d)=>{if(!running)d(null)}}],
    onOpen:()=>{onSeg('bOp',(v)=>{op=v;list.forEach((x)=>{x.st='';x.cls=''});draw()});onSeg('bMode',(v)=>{o.mode=v});onSeg('bFmt',(v)=>{o.format=v});
      byId('bFiles').onclick=async()=>{const p=await invoke('pick_files',{title:'اختر ملفات مضغوطة',archives:true});if(p.length)add(p)};byId('bDir').onclick=async()=>{const f=await pickFolder(null,'اختر مجلدًا فيه ملفات مضغوطة');if(f)add([f])};
      byId('bPick').onclick=async()=>{const f=await pickFolder(dest);if(f){dest=f;draw()}};byId('bBeside').onclick=()=>{dest=null;draw()};
      byId('bList').onclick=(e)=>{const b=e.target.closest('[data-x]');if(b){list.splice(+b.dataset.x,1);draw()}};draw()}})}

/* ================= search in many archives ================= */
let searchHit=null;
if(DESKTOP)TAURI.event.listen('search-hit',(e)=>{if(searchHit)searchHit(e.payload)}).catch(()=>{});
async function searchDialog(){let folder=store.get('searchDir',null),jobId=null,running=false,bad=0,n=0;const found=[];
  const end=()=>{searchHit=null;if(jobId)invoke('cancel_job',{id:jobId}).catch(()=>{})};
  await ui.modal({title:'بحث داخل الملفات المضغوطة',wide:true,html:`<div class="form"><div class="f"><span class="lbl">البحث في مجلد</span><div class="dirp"><code id="sDir">${folder?pathHtml(folder):'لم يُختر بعد'}</code><button class="btn sm" id="sPick">اختيار</button></div></div>
    <div class="f"><label for="sQ">اسم الملف أو جزء منه</label><input id="sQ" class="inp" dir="auto" spellcheck="false" placeholder="مثل: تقرير 2026"></div><div class="muted" id="sSt" role="status"></div><div class="hits" id="sHits"></div></div>`,
    buttons:[{text:'بحث',cls:'primary',id:'sGo',fn:async()=>{if(running){invoke('cancel_job',{id:jobId});return}
      const q=byId('sQ').value.trim(),st=byId('sSt'),box=byId('sHits');if(!folder){byId('sPick').click();return}if(!q){byId('sQ').focus();return}
      if(work.busy){ui.toast('توجد عملية جارية. انتظر حتى تنتهي.');return}
      running=true;byId('sGo').textContent='إيقاف';box.innerHTML='';found.length=0;bad=n=0;st.textContent='جارٍ جمع الملفات…';
      searchHit=(h)=>{if(h.problem){bad++;return}n+=h.count;const i=found.push(h)-1;if(i<100)box.insertAdjacentHTML('beforeend',`<div class="hit"><h4>${ic('file-archive')}<bdi title="${esc(h.path)}">${esc(h.name)}</bdi><small>${count(h.count,'hit')}</small></h4>${h.items.slice(0,8).map((e,j)=>`<button data-i="${i}" data-j="${j}"><bdi>${esc(nameOf(e.p))}</bdi>${e.p.includes('/')?`<small><bdi>${esc(e.p.slice(0,e.p.lastIndexOf('/')))}</bdi></small>`:''}</button>`).join('')}</div>`)};
      let msg='';try{const paths=await invoke('find_archives',{paths:[folder]});if(!paths.length)msg='لا توجد ملفات مضغوطة في هذا المجلد.';
        else{await runJob('search_archives',{paths,query:q},(p,f)=>{if(st.isConnected)st.textContent=`${p||0}% · ${baseName(f)}`},(x)=>{jobId=x});msg=`${n?count(n,'hit'):'لا توجد نتائج'} في ${count(paths.length,'file')}`}}
      catch(e){msg=String(e)==='cancelled'?`أُوقف البحث · ${count(n,'hit')}`:errText(e)}
      running=false;jobId=null;if(st.isConnected){st.textContent=msg+(bad?` · تعذر البحث في ${count(bad,'file')} (محمي أو تالف)`:'');byId('sGo').textContent='بحث'}}},{text:'إغلاق',cls:'ghost',value:null}],
    onOpen:(done)=>{byId('sPick').onclick=async()=>{const f=await pickFolder(folder);if(f){folder=f;store.set('searchDir',f);byId('sDir').innerHTML=pathHtml(f);byId('sQ').focus()}};
      byId('sHits').onclick=(e)=>{const b=e.target.closest('button');if(!b)return;const h=found[+b.dataset.i];end();done(null);setTimeout(()=>openArchive(h.path,h.items[+b.dataset.j].p),running?300:0)}}});end()}

/* ================= settings ================= */
async function openSettings(){const vault=await invoke('vault_list').catch(()=>[]);
  const vaultHtml=(v)=>v.length?`<ul class="blist">${v.map((x)=>`<li>${ic('key-round')}<bdi>${esc(x.label)}</bdi><span class="st">••••••</span><button class="mini" data-del="${x.id}" title="حذف" aria-label="حذف">${ic('trash-2')}</button></li>`).join('')}</ul>`:'<p class="set-p">لا توجد كلمات سر محفوظة.</p>';
  await ui.modal({title:'الإعدادات',wide:true,dirty:()=>byId('vaP').value!=='',html:`<div class="sets">
    <section class="set-sec"><h4><span data-ic="palette"></span>المظهر</h4>
      <div class="set-line"><span><b>الألوان</b></span>${seg('setLook',[['auto','حسب ويندوز'],['dark','داكن'],['light','فاتح']],look.theme)}</div>
      <div class="set-line"><span><b>الحركة</b></span>${seg('setMotion',[['auto','حسب ويندوز'],['full','عادية'],['calm','قليلة']],look.motion)}</div></section>
    <section class="set-sec"><h4><span data-ic="monitor"></span>ويندوز</h4>
      <div class="set-line"><span><b>البرنامج الافتراضي</b><small>ليفتح NapZip الملفات المضغوطة عند الضغط عليها مرتين. في صفحة ويندوز اختر الصيغ التي تريدها.</small></span><button class="btn sm" id="setDef">فتح إعدادات ويندوز</button></div>
      <p class="set-note" style="margin-bottom:0">في مستكشف الملفات: كليك يمين على أي ملف، ثم «إظهار مزيد من الخيارات»، ثم NapZip.</p></section>
    <section class="set-sec"><h4><span data-ic="key-round"></span>كلمات السر المحفوظة</h4><p class="set-p">مشفّرة لحسابك على هذا الجهاز، وتُجرَّب تلقائيًا على الملفات المحمية.</p><div id="setVault">${vaultHtml(vault)}</div>
      <div class="two" style="margin-top:10px"><input id="vaL" class="inp" placeholder="الاسم، مثل: ملفات العمل" aria-label="اسم كلمة السر"><div class="withb"><input id="vaP" class="inp" type="password" autocomplete="new-password" dir="auto" placeholder="كلمة السر" aria-label="كلمة السر"><button class="btn" id="vaAdd">إضافة</button></div></div></section>
    <section class="set-sec"><h4><span data-ic="keyboard"></span>اختصارات الكيبورد</h4><div class="keys2">${[['فتح ملف','Ctrl+O'],['ضغط ملفات','Ctrl+N'],['فك الضغط','Ctrl+E'],['بحث في الملف','Ctrl+F'],['تحديد الكل','Ctrl+A'],['إعادة تسمية','F2'],['حذف','Delete'],['المجلد السابق','Backspace'],['تراجع عن التعديل','Ctrl+Z'],['الملف المفتوح التالي','Ctrl+Tab'],['إغلاق الملف','Ctrl+W']].map(([a,b])=>`<div><span>${a}</span><span><kbd>${b}</kbd></span></div>`).join('')}</div></section>
    <section class="set-sec"><div class="about"><img src="img/logo.png" alt=""><div><b>NapZip</b><small>الإصدار ${ltr(APP_VERSION)}</small></div><button class="btn sm" id="setUpd">البحث عن تحديث</button></div>
      <label class="ck" style="margin:12px 0"><input type="checkbox" id="setAuto" ${store.get('autoUpd',true)?'checked':''}><span>البحث عن تحديث عند فتح البرنامج</span></label>
      <div class="set-line"><span><b>سجل الأخطاء</b><small>للإبلاغ عن مشكلة. لا يحتوي على أسماء ملفاتك ولا مجلداتك.</small></span><button class="btn sm" id="setLog">نسخ السجل</button></div>
      <div class="links"><a data-link="${REPO}" tabindex="0" role="link">${ic('external-link')}صفحة البرنامج على GitHub</a><a data-link="${REPO}/issues" tabindex="0" role="link">${ic('message-square')}اقتراح أو مشكلة</a><a data-link="https://www.7-zip.org" tabindex="0" role="link">${ic('package-open')}محرك الضغط: 7-Zip للمطور Igor Pavlov</a></div></section></div>`,
    buttons:[{text:'إغلاق',cls:'primary',value:null}],
    onOpen:(done)=>{onSeg('setLook',(v)=>{look.theme=v;store.set('look',v);applyLook()});onSeg('setMotion',(v)=>{look.motion=v;store.set('motion',v);applyLook()});
      byId('setDef').onclick=()=>invoke('default_apps').catch(fail);byId('setUpd').onclick=()=>{done(null);updCheck(true)};byId('setAuto').onchange=(e)=>store.set('autoUpd',e.target.checked);
      byId('setLog').onclick=async()=>{const l=logRead();if(!l.length)return ui.toast('السجل فارغ: لم يحدث أي خطأ.','success');const ok=await copyText(l.join('\n'));ui.toast(ok?'نُسخ السجل':'تعذر النسخ',ok?'success':'error')};
      const redraw=async()=>{byId('setVault').innerHTML=vaultHtml(await invoke('vault_list'))};
      byId('vaAdd').onclick=async()=>{const p=byId('vaP').value,l=byId('vaL').value.trim()||'كلمة سر';if(!p)return byId('vaP').focus();try{await invoke('vault_add',{label:l,password:p});byId('vaP').value=byId('vaL').value='';redraw()}catch(e){fail('failed:vault')}};
      byId('setVault').onclick=async(e)=>{const b=e.target.closest('[data-del]');if(b){await invoke('vault_remove',{id:+b.dataset.del}).catch(fail);redraw()}};
      const link=(e)=>{const a=e.target.closest('[data-link]');if(a&&(e.type==='click'||e.key==='Enter'))invoke('open_link',{url:a.dataset.link}).catch(()=>{})};$('.links').onclick=link;$('.links').onkeydown=link;$('#mBody .segx button.on').focus()}})}

/* ================= updates ================= */
let upd=null;
/* The changelog of the new version, written in Markdown. */
function notesHtml(n){const t=esc(String(n).replace(/^\s*#\s.*\n+/,'').trim()).replace(/\*\*(.+?)\*\*/g,'<b>$1</b>').replace(/`(.+?)`/g,'$1');let h='',ul=false;
  for(const l of t.split('\n')){const li=l.match(/^\s*[-*]\s+(.*)/);if(li){h+=(ul?'':'<ul>')+`<li>${li[1]}</li>`;ul=true;continue}if(ul){h+='</ul>';ul=false}
    if(/^#+\s/.test(l))h+=`<h4>${l.replace(/^#+\s/,'')}</h4>`;else if(l.trim()&&!/^-+$/.test(l.trim()))h+=`<p>${l}</p>`}return `<div class="md">${h}${ul?'</ul>':''}</div>`}
async function updShow(){if(await ui.modal({title:`يوجد إصدار جديد: ${upd.version}`,wide:true,html:`<p class="muted" style="margin:0 0 8px">لديك الآن الإصدار ${ltr(APP_VERSION)}. عند التحديث يُغلق البرنامج، ثم يفتح من جديد.</p>${upd.notes?notesHtml(upd.notes):''}`,buttons:[{text:'تحديث الآن',cls:'primary',value:true},{text:'لاحقًا',cls:'ghost',value:null}]}))updInstall()}
/* Asked for: a window opens at once and gives the result. By itself: only a bar, and only when there is something new. */
async function updCheck(manual){if(!DESKTOP||(!manual&&!store.get('autoUpd',true)))return;let open=false,failed=false,u=null;
  if(manual){open=true;ui.modal({title:'البحث عن تحديث',html:'<p style="margin:0 0 12px">جارٍ البحث…</p><span class="pbar wait"><i></i></span>',buttons:[{text:'إغلاق',cls:'ghost',value:null}]}).then(()=>{open=false})}
  try{u=await invoke('check_update',{auto:!manual})}catch(e){failed=true}
  if(u){upd=u;byId('updTitle').textContent=`يوجد إصدار جديد: ${u.version}`;byId('updBar').hidden=false}
  if(!manual||!open)return;if(u)return updShow();
  if(failed)ui.alert('البحث عن تحديث','تعذر الوصول إلى صفحة التحديثات. تأكد من الإنترنت ثم أعد المحاولة.');else ui.alert('البحث عن تحديث',`لديك أحدث إصدار (${APP_VERSION}).`)}
async function updInstall(){if(work.busy)return ui.alert('التحديث','توجد عملية جارية. حدّث البرنامج بعد انتهائها.');if(!await held.check(true))return;
  const bs=['updNow','updNotes','updLater'].map(byId);bs.forEach((b)=>{b.disabled=true});byId('updBar').hidden=false;byId('updTitle').textContent='جارٍ تنزيل التحديث…';let un=null;
  try{un=await TAURI.event.listen('update-progress',(e)=>{const [d,n]=e.payload;byId('updTitle').textContent=n?`جارٍ تنزيل التحديث ${Math.round(d/n*100)}%`:'جارٍ تنزيل التحديث…'});await invoke('install_update')}
  catch(e){byId('updTitle').textContent=`يوجد إصدار جديد: ${upd.version}`;ui.alert('التحديث',String(e)==='working'?'توجد عملية جارية. حدّث البرنامج بعد انتهائها.':'تعذر تثبيت التحديث. أعد المحاولة لاحقًا.')}finally{bs.forEach((b)=>{b.disabled=false});if(un)un()}}
byId('updLater').onclick=()=>{byId('updBar').hidden=true};byId('updNotes').onclick=updShow;byId('updNow').onclick=updInstall;
