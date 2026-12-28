/* NapZip — the small window: extract or compress straight from File Explorer */
'use strict';
const box=byId('q');let queue=[],running=false,jobId=null,problems=[],last=null,stopped=false;
const close=()=>invoke('close_now');
/* The ✕ is a cancel: the job stops and cleans up, then the window closes. */
const onClose=()=>{stopped=true;close()};
const say=(title,text,extra='')=>{box.innerHTML=`<h1>${title}</h1><p id="qF">${text}</p>${extra}`};
function working(title){say(title,'',`<span class="pbar wait" id="qB"><i></i></span><div class="row"><button class="btn sm" id="qStop">إلغاء</button></div>`);
  byId('qStop').onclick=()=>{stopped=true;byId('qStop').disabled=true;if(jobId)invoke('cancel_job',{id:jobId}).catch(()=>{})};
  return (p,f)=>{const b=byId('qB');if(!b)return;b.classList.toggle('wait',p==null);if(p!=null)$('i',b).style.width=p+'%';byId('qF').innerHTML=(p!=null?ltr(p+'%')+' · ':'')+`<bdi>${esc(f?baseName(f):'')}</bdi>`}}
/* Resolves true when unlocked, false when this file should be left. */
function password(path){return new Promise((res)=>{say('الملف محمي بكلمة سر',`<bdi>${esc(baseName(path))}</bdi>`,`<div class="withb"><input id="qPw" class="inp" type="password" autocomplete="off" dir="auto" placeholder="كلمة السر" aria-label="كلمة السر"></div><label class="ck"><input type="checkbox" id="qSave"><span>حفظ كلمة السر</span></label><div class="row"><button class="btn sm primary" id="qOk">متابعة</button><button class="btn sm ghost" id="qNo">إلغاء</button></div>`);
  const i=byId('qPw'),ok=byId('qOk');i.focus();const go=async()=>{if(!i.value)return i.focus();ok.disabled=true;try{if(await runJob('unlock',{path,password:i.value,save:byId('qSave').checked}))return res(true);byId('qF').textContent=ERR.wrongPassword}catch(e){if(String(e)==='failed:vault')return res(true);byId('qF').textContent=errText(e)}ok.disabled=false;i.select()};
  ok.onclick=go;i.onkeydown=(e)=>{if(e.key==='Enter')go();if(e.key==='Escape')res(false)};byId('qNo').onclick=()=>res(false)})}
async function one(path,verb,i,n){const nm=`<bdi>${esc(baseName(path))}</bdi>`,title=`فك ${nm}${n>1?` (${i} من ${n})`:''}`;
  for(;;){const watch=working(title);try{last=await runJob('extract',{path,dest:null,mode:verb==='folder'?'folder':'smart',conflict:'rename',items:[],base:'',recycle:false},watch,(x)=>{jobId=x});if(last.warnings.length)problems.push([path,last.warnings[0]]);return}
    catch(e){if(isPw(e)){if(await password(path))continue;return}if(String(e)!=='cancelled')problems.push([path,errText(e),partOf(e)]);return}}}
async function zip(paths){const s=await invoke('sources_info',{paths}),dest=await invoke('archive_path',{folder:s.folder,name:s.name,ext:'zip',free:true}),watch=working(`ضغط ${paths.length===1?`<bdi>${esc(baseName(paths[0]))}</bdi>`:count(paths.length,'item')}`);
  try{const r=await runJob('compress',{opts:{sources:paths,dest,format:'zip',level:5,verify:true},recycle:false},watch,(x)=>{jobId=x});last={select:r.file};if(r.skipped.length)problems.push([r.file,'بعض الملفات لم تُضف لأنها مفتوحة أو لا يمكن قراءتها.'])}
  catch(e){if(String(e)!=='cancelled')problems.push([dest,errText(e)])}}
async function run(){if(running)return;running=true;problems=[];last=null;stopped=false;
  while(queue.length&&!stopped){const t=queue.shift();if(t.verb==='zip')await zip(t.paths).catch((e)=>problems.push([t.paths[0],errText(e)]));
    else{const s=await invoke('sort_paths',{paths:t.paths}).catch(()=>null),list=s&&s.archives.length?s.archives:t.paths;for(const [i,p] of list.entries()){if(stopped)break;await one(p,t.verb,i+1,list.length)}}}
  running=false;queue=stopped?[]:queue;
  if(queue.length)return run();
  if(problems.length){const [p,m,part]=problems[0];say(problems.length===1?'لم تكتمل العملية':`لم تكتمل العملية في ${count(problems.length,'file')}`,`<bdi>${esc(baseName(p))}</bdi>: ${esc(m)}`,`<div class="row"><button class="btn sm primary" id="qX">إغلاق</button>${part?'<button class="btn sm" id="qPart">فتح المجلد</button>':'<button class="btn sm" id="qMain">فتح في NapZip</button>'}</div>`);
    byId('qX').onclick=close;if(part)byId('qPart').onclick=()=>invoke('reveal',{path:part}).catch(()=>{}).finally(close);else byId('qMain').onclick=async()=>{await invoke('open_in_main',{paths:[p]});close()};byId('qX').focus();return}
  if(stopped||!last)return close();
  say('تم','',`<span class="pbar"><i style="width:100%"></i></span><div class="row"><button class="btn sm" id="qShow">عرض</button></div>`);byId('qShow').onclick=()=>invoke('reveal',{path:last.select||last.folder}).finally(close);
  setTimeout(()=>{if(!running&&byId('qShow'))close()},1500)}
async function take(){queue.push(...await invoke('take_tasks'));if(queue.length)run()}
(async()=>{if(!DESKTOP)return;initTitleBar($('.q-top'));await TAURI.event.listen('tasks',take).catch(()=>{});await invoke('app_ready',{dark:isDark()}).catch(()=>{});lookReady=true;take()})();
