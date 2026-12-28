/* NapZip — buttons, dropped files, shortcuts and start */
'use strict';
const openPicker=async()=>{const p=await invoke('pick_files',{title:'اختر ملفًا مضغوطًا',archives:true}).catch(()=>[]);if(p.length)openAll(p)};
byId('btnOpen').onclick=byId('homeOpen').onclick=openPicker;
byId('btnNew').onclick=byId('homeFiles').onclick=()=>newArchive(false);byId('homeFolder').onclick=()=>newArchive(true);
byId('toolBatch').onclick=()=>batchDialog([]);byId('toolSearch').onclick=searchDialog;byId('toolConvert').onclick=async()=>{const p=await invoke('pick_files',{title:'اختر الملف',archives:true}).catch(()=>[]);if(p.length===1)convertDialog(p[0]);else if(p.length)batchDialog(p,'convert')};
byId('bExtractTo').onclick=extractDialog;byId('bConvert').onclick=()=>convertDialog(cur.path);byId('btnSettings').onclick=openSettings;

/* Several archives to open: a tab for each; a lot of them are better handled as a list. */
async function openAll(list){if(list.length>10)return batchDialog(list);for(const p of list)await openArchive(p)}
/* Archives open; anything else is compressed, or added to the open archive. */
async function takePaths(paths,verb){if(!paths.length)return;if(verb)await ui.free();if(verb==='compress')return compressDialog(paths);
  const s=await invoke('sort_paths',{paths});
  if(verb==='open'){if(s.all.length===1&&!s.folders)return openArchive(s.all[0]);if(s.archives.length&&!s.other)return openAll(s.archives);return compressDialog(s.all)}
  if(cur.path&&cur.info.listing&&cur.info.listing.editable){const arc=s.archives.length&&!s.other;
    const c=await ui.modal({title:'ماذا تريد؟',html:`<p style="margin:0">${s.all.length===1?`<bdi>${esc(baseName(s.all[0]))}</bdi>`:count(s.all.length,'item')}</p>`,buttons:[...(arc?[{text:'فتح',cls:'primary',value:'open'}]:[]),{text:cur.dir?'إضافة إلى هذا المجلد':'إضافة إلى الملف المفتوح',cls:arc?'':'primary',value:'add'},{text:'ملف مضغوط جديد',value:'new'},{text:'إلغاء',cls:'ghost',value:null}]});
    if(!c)return;if(c==='add')return doAdd(s.all);if(c==='new')return compressDialog(s.all)}
  if(s.archives.length&&!s.other)return s.archives.length===1?openArchive(s.archives[0]):batchDialog(s.archives);
  if(!s.other&&!s.archives.length)return openArchive(s.all[0]);// a later part of a split archive
  compressDialog(s.all)}
async function takeTasks(){for(const t of await invoke('take_tasks'))await takePaths(t.paths,t.verb).catch(fail)}

document.addEventListener('keydown',(e)=>{if(!byId('modal').hidden||!byId('ask').hidden||e.target.id==='rn')return;const k=keyOf(e),c=e.ctrlKey||e.metaKey,typing=e.target.matches('input,textarea,select');
  if(c&&k==='o'){e.preventDefault();openPicker()}else if(c&&k==='n'){e.preventDefault();newArchive(false)}else if(c&&k===','){e.preventDefault();openSettings()}
  else if(c&&(e.key==='Tab'||e.key==='PageDown'||e.key==='PageUp')){e.preventDefault();nextTab(e.key==='PageUp'||(e.key==='Tab'&&e.shiftKey)?-1:1)}
  else if(c&&k==='z'&&!e.target.matches('input,textarea')){e.preventDefault();undoEdit()}
  if(!cur.path)return;
  if(c&&k==='w'){e.preventDefault();closeArchive();return}
  if(c&&k==='f'){e.preventDefault();byId('q').focus();byId('q').select()}
  else if(c&&k==='e'){e.preventDefault();byId('bExtract').click()}
  else if(c&&k==='a'&&!typing&&!e.target.closest('pre')){getSelection().removeAllRanges();cur.sel=new Set(cur.rows.map((r)=>r.p));drawList();drawBar();drawSide()}
  else if(e.key==='Delete'&&!typing)doDelete();else if(e.key==='F2'&&!typing)doRename();
  else if(e.key==='Escape'){if(cur.q){byId('q').value='';cur.q='';drawAll();byId('list').focus()}else if(cur.sel.size){cur.sel.clear();drawList();drawBar();drawSide()}}
  else if(e.key==='ArrowDown'&&e.target.id==='q'){e.preventDefault();byId('list').focus()}});

async function start(){fillIcons();drawRecent();drawFoot();if(!DESKTOP)return;document.body.classList.add('desktop');
  try{initTitleBar($('.top'))}catch(e){}
  try{const on=TAURI.event.listen;
    await on('tasks',()=>takeTasks());
    await on('tauri://drag-enter',()=>document.body.classList.add('dragging'));await on('tauri://drag-leave',()=>document.body.classList.remove('dragging'));
    await on('tauri://drag-drop',(e)=>{document.body.classList.remove('dragging');const p=(e.payload&&e.payload.paths)||[];if(!byId('modal').hidden||!byId('ask').hidden){ui.toast('أغلق النافذة المفتوحة أولًا.');return}takePaths(p).catch(fail)})}catch(e){}
  await invoke('app_ready',{dark:isDark()}).catch(()=>{});lookReady=true;takeTasks().catch(()=>{});setTimeout(()=>updCheck(false),4000);
  const v=await invoke('vault_trouble').catch(()=>null);
  if(v==='restored')ui.toast('تعذرت قراءة كلمات السر المحفوظة، فاستُرجعت من نسختها الاحتياطية.','info',null,10000);
  else if(v==='lost')await ui.alert('كلمات السر المحفوظة','تعذرت قراءة كلمات السر المحفوظة، وهذا يحدث إذا تلف ملفها أو أُعيد تعيين كلمة سر ويندوز. الملف القديم محفوظ جانبًا ولن يُحذف، ويمكنك إضافتها من جديد من الإعدادات.');
  setTimeout(()=>held.check(),1500)}
start();
