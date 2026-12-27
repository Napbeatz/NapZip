/* NapZip — buttons, dropped files, shortcuts and start */
'use strict';
const openPicker=async()=>{const p=await invoke('pick_files',{title:'اختر ملفًا مضغوطًا',archives:true}).catch(()=>[]);if(p.length===1)openArchive(p[0]);else if(p.length)batchDialog(p)};
byId('btnOpen').onclick=byId('homeOpen').onclick=openPicker;
byId('btnNew').onclick=byId('homeFiles').onclick=()=>newArchive(false);byId('homeFolder').onclick=()=>newArchive(true);
byId('toolBatch').onclick=()=>batchDialog([]);byId('toolSearch').onclick=searchDialog;byId('toolConvert').onclick=async()=>{const p=await invoke('pick_files',{title:'اختر الملف',archives:true}).catch(()=>[]);if(p.length===1)convertDialog(p[0]);else if(p.length)batchDialog(p,'convert')};
byId('bExtractTo').onclick=extractDialog;byId('bConvert').onclick=()=>convertDialog(cur.path);byId('btnSettings').onclick=openSettings;

/* Archives open; anything else is compressed, or added to the open archive. */
async function takePaths(paths,verb){if(!paths.length)return;if(verb==='compress')return compressDialog(paths);
  const s=await invoke('sort_paths',{paths});
  if(verb==='open'){if(s.all.length===1&&!s.folders)return openArchive(s.all[0]);if(s.archives.length&&!s.other)return s.archives.length===1?openArchive(s.archives[0]):batchDialog(s.archives);return compressDialog(s.all)}
  if(cur.path&&cur.info.listing&&cur.info.listing.editable){const arc=s.archives.length&&!s.other;
    const c=await ui.modal({title:'ماذا تريد؟',html:`<p style="margin:0">${s.all.length===1?`<bdi>${esc(baseName(s.all[0]))}</bdi>`:count(s.all.length,'item')}</p>`,buttons:[...(arc?[{text:'فتح',cls:'primary',value:'open'}]:[]),{text:cur.dir?'إضافة إلى هذا المجلد':'إضافة إلى الملف المفتوح',cls:arc?'':'primary',value:'add'},{text:'ملف مضغوط جديد',value:'new'},{text:'إلغاء',cls:'ghost',value:null}]});
    if(!c)return;if(c==='add')return doAdd(s.all);if(c==='new')return compressDialog(s.all)}
  if(s.archives.length&&!s.other)return s.archives.length===1?openArchive(s.archives[0]):batchDialog(s.archives);
  if(!s.other&&!s.archives.length)return openArchive(s.all[0]);// a later part of a split archive
  compressDialog(s.all)}
async function takeTasks(){for(const t of await invoke('take_tasks'))await takePaths(t.paths,t.verb).catch(fail)}

document.addEventListener('keydown',(e)=>{if(!byId('modal').hidden||e.target.id==='rn')return;const k=keyOf(e),c=e.ctrlKey||e.metaKey,typing=e.target.matches('input,textarea,select');
  if(c&&k==='o'){e.preventDefault();openPicker()}else if(c&&k==='n'){e.preventDefault();newArchive(false)}else if(c&&k===','){e.preventDefault();openSettings()}
  if(!cur.path)return;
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
    await on('tauri://drag-drop',(e)=>{document.body.classList.remove('dragging');const p=(e.payload&&e.payload.paths)||[];if(!byId('modal').hidden){ui.toast('أغلق النافذة المفتوحة أولًا.');return}takePaths(p).catch(fail)})}catch(e){}
  await invoke('app_ready',{dark:isDark()}).catch(()=>{});lookReady=true;takeTasks().catch(()=>{});setTimeout(()=>updCheck(false),4000)}
start();
