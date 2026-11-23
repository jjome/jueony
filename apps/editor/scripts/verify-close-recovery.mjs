import puppeteer from 'puppeteer-core';import {spawn} from 'node:child_process';import {createHash} from 'node:crypto';import {readFile,writeFile,mkdir} from 'node:fs/promises';import {resolve,dirname,isAbsolute} from 'node:path';import {fileURLToPath,pathToFileURL} from 'node:url';import assert from 'node:assert/strict';
for(const k of ['JUEONY_TEST_DIST','JUEONY_ENGINE_PACKAGE','JUEONY_TEST_OUTPUT'])assert.ok(isAbsolute(process.env[k]??''),k+' requires absolute path');
const app=resolve(dirname(fileURLToPath(import.meta.url)),'..'),repo=resolve(app,'../..'),dist=resolve(process.env.JUEONY_TEST_DIST),pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE),out=resolve(process.env.JUEONY_TEST_OUTPUT),port=Number(process.env.JUEONY_TEST_PORT??4438),origin='http://127.0.0.1:'+port,delay=ms=>new Promise(r=>setTimeout(r,ms)),sha=b=>createHash('sha256').update(b).digest('hex');
await mkdir(out,{recursive:true});
const build=JSON.parse(await readFile(resolve(dist,'build-evidence.json'),'utf8'));
const wasm=await readFile(resolve(pkg,'rhwp_bg.wasm'));
const engine=JSON.parse(await readFile(resolve(pkg,'jueony-engine-build.json'),'utf8'));
assert.equal(sha(wasm),engine.wasmSha256);
assert.equal(build.engineWasmSha256,engine.wasmSha256);
const mod=await import(pathToFileURL(resolve(pkg,'rhwp.js')));
await mod.default({module_or_path:wasm});
const {HwpDocument}=mod;
if(await fetch(origin+'/api/health').then(()=>true,()=>false))throw Error('Own test port occupied');const server=spawn(process.execPath,[process.env.JUEONY_TEST_SERVER??'apps/launcher/server.mjs'],{cwd:repo,windowsHide:true,stdio:'ignore',env:{...process.env,JUEONY_PORT:String(port),JUEONY_DIST:dist,JUEONY_CONNECTION_STORE:'memory'}}),results=[],failures=[],observations=[],pageErrors=[],consoleErrors=[],externalRequests=[];let browser,page,sequence=0;
const active=async()=>(await page.$('.editor-frame:not([hidden])')).contentFrame();async function services(){const f=await active();await f.evaluate(()=>{if(window.__closeServices)return;const a=window.rhwpStudio.automation;a.registerCommand({id:'ext:close-inspect',label:'검수',canExecute:()=>true,execute:s=>window.__closeServices=s});a.execute('ext:close-inspect');a.unregisterCommand('ext:close-inspect');});return f;}
function fixture(){const d=HwpDocument.createEmpty();try{d.createBlankDocument();d.insertText(0,0,0,'CLOSE RECOVERY SOURCE');return [...d.exportHwpx()];}finally{d.free();}}
async function command(f,id){assert.equal((await f.evaluate(id=>window.jueonyEditor.executeCommand(id),id)).ok,true);await delay(100);}
async function edit(f,text){await f.evaluate(text=>{const ih=window.__closeServices.getInputHandler(),pos=ih.getCursorPosition();ih.executeOperation({kind:'snapshot',operationType:'fixture-close-edit',operation:w=>{w.insertText(0,0,0,text);return pos;}});},text);await delay(150);}
async function records(){return page.evaluate(async()=>{const db=await new Promise((resolve,reject)=>{const r=indexedDB.open('jueony-workspaces',1);r.onsuccess=()=>resolve(r.result);r.onerror=()=>reject(r.error);});try{return await new Promise((resolve,reject)=>{const r=db.transaction('documents').objectStore('documents').getAll();r.onsuccess=()=>resolve(r.result.map(d=>({...d,bytes:[...d.bytes],fileConnection:d.fileConnection?{fingerprint:d.fileConnection.fingerprint,handleName:d.fileConnection.handle.name}:undefined})));r.onerror=()=>reject(r.error);});}finally{db.close();}});}
async function settings(enabled){const f=await services();await command(f,'tool:options');await f.waitForSelector('.opt-body');await f.click('.opt-body .dialog-tab[data-tab=file]');await f.$eval('#opt-recovery-enabled',e=>{if(e.checked)e.click();});await f.$eval('#opt-idle-save-enabled',(e,v)=>{if(e.checked!==v)e.click();},enabled);await f.$eval('#opt-idle-save-enabled',e=>{const n=e.closest('.opt-autosave-row').querySelector('input[type=number]');n.value='5';n.dispatchEvent(new Event('input',{bubbles:true}));});await f.click('.modal-overlay .dialog-btn-primary');await page.waitForFunction(v=>(JSON.parse(localStorage.getItem('rhwp-settings')).autosave.idleSaveEnabled??true)===v,{timeout:5000},enabled);await delay(100);}
async function capture(f){const v=await f.evaluate(async()=>{const a=window.jueonyEditor,s=window.__closeServices,ih=s.getInputHandler(),r=a.recovery();if(!r)throw Error('Unexpected busy recovery');return {state:a.state(),bytes:[...r.bytes],history:ih.history.peekUndoTop()?.type??null,cursor:ih.getCursorPosition(),structure:a.snapshot().structure,hasSource:a.fileHandle()===window.__closeSource,disk:[...new Uint8Array(await(await window.__closeSource.getFile()).arrayBuffer())]};});return {...v,tabs:await page.$$eval('.document-tab-wrap',es=>es.map(e=>({label:e.querySelector('.document-tab').textContent,active:e.classList.contains('is-active')}))),records:await records()};}
async function prepare(){const f=await services(),name='close-fixture-'+(++sequence)+'.hwpx';await f.evaluate(async(bytes,name)=>{const dir=await(await navigator.storage.getDirectory()).getDirectoryHandle('jueony-close-review',{create:true}),h=await dir.getFileHandle(name,{create:true}),w=await h.createWritable();await w.write(new Uint8Array(bytes));await w.close();window.__closeSource=h;await window.jueonyEditor.open(new Uint8Array(bytes),name,h,false);},fixture(),name);await settings(true);await edit(f,'UNSAVED CHECKPOINT ');for(let i=0;i<80;i++){const r=(await records()).find(d=>d.name===name&&d.dirty);if(r){await settings(false);await delay(100);return {f,name,record:r};}await delay(150);}throw Error('Dirty checkpoint not created');}
async function saveProtected(f,password){
 await f.evaluate(()=>{Object.defineProperty(window,'showSaveFilePicker',{configurable:true,value:async options=>(await navigator.storage.getDirectory()).getFileHandle(options.suggestedName,{create:true})});});
 await command(f,'file:save-as-hwp');
 await f.waitForSelector('.modal-overlay input[type=text]');
 await f.$eval('.modal-overlay input[type=text]',input=>{input.value='protected-checkpoint';});
 await f.click('.modal-overlay .dialog-btn:not(.dialog-footer button)');
 await f.waitForSelector('#hwp-save-password-input');
 await f.type('#hwp-save-password-input',password);await f.type('#hwp-save-password-confirmation',password);
 await f.click('.modal-overlay .dialog-btn-primary');
 await f.waitForFunction(()=>window.jueonyEditor.isRecoveryProtected()&&window.jueonyEditor.fileHandle()?.name==='protected-checkpoint.hwp');
}
async function closeChoice(value){await page.click('.document-tab-wrap.is-active .close-tab');await page.waitForSelector('#close-document[open]');await page.click('#close-document button[value='+value+']');await page.waitForFunction(()=>!document.getElementById('close-document').open);await delay(180);}
async function finalDiscard(id){await closeChoice('discard');await page.waitForFunction(()=>document.querySelectorAll('.document-tab-wrap').length===1&&document.querySelector('.document-tab')?.textContent.includes('새 문서'),{timeout:20000});assert.equal((await records()).some(d=>d.id===id),false);const f=await services();await f.waitForFunction(()=>!window.jueonyEditor.state().dirty);assert.equal(await f.evaluate(()=>window.jueonyEditor.state().name),'새 문서.hwp');}
let regularReady=false;
const stalledFrames=new WeakSet();
async function watchPage(target){
 target.on('pageerror',error=>pageErrors.push(String(error)));
 target.on('console',message=>{if(message.type()==='error')consoleErrors.push(message.text());});
 target.on('dialog',dialog=>dialog.accept());
 await target.setRequestInterception(true);
 target.on('request',request=>{
  const url=new URL(request.url());
  if(url.origin!==origin&&!['data:','blob:'].includes(url.protocol)){
   externalRequests.push(request.url());
   void request.abort();
  } else if(url.pathname==='/editor.html'&&stalledFrames.delete(target)){
   void request.respond({status:200,contentType:'text/html',body:'<!doctype html><title>Preparing editor</title>'});
  } else void request.continue();
 });
}
async function ready(target){
 await target.goto(origin);
 try { await target.waitForFunction(()=>document.getElementById('app-status')?.textContent.includes('준비 완료'),{timeout:90000}); }
 catch(error) {
  const status=await target.$eval('#app-status',element=>element.textContent).catch(()=>undefined);
  throw new Error('Editor startup did not complete. '+(status??''),{cause:error});
 }
}
async function scenario(name,run,regular=true) {
 if(process.env.JUEONY_TEST_CASE&&!new RegExp(process.env.JUEONY_TEST_CASE).test(name))return;
 try {
  if(regular&&!regularReady){await ready(page);regularReady=true;}
  await run();
  results.push(name);
  console.log('PASS',name);
 } catch(error) {
  failures.push({name,error:String(error),stack:error.stack});
  console.error('FAIL',name,error.stack);
  const settings=await page.evaluate(()=>localStorage.getItem('rhwp-settings')).catch(()=>null);
  await writeFile(out+'/failure-'+failures.length+'.json',JSON.stringify({settings,error:String(error)},null,2));
  await page.screenshot({path:out+'/failure-'+failures.length+'.png'}).catch(()=>{});
 }
}
async function withDesktopFixture(run,initial=[]) {
 const previous=page,context=await browser.createBrowserContext();
 try {
  page=await context.newPage();
  await watchPage(page);
  await page.evaluateOnNewDocument(()=>{
   if(window!==window.top)return;
   window.__exitCalls=0;
   const appWindow={
    onCloseRequested:async listener=>{window.__testClose=()=>listener({preventDefault(){}});return ()=>{};},
    async destroy() {
     window.__exitCalls++;
     if(window.__holdDestroy)await new Promise(resolve=>{window.__releaseDestroy=resolve;});
     if(window.__refuseDestroy)throw new Error('fixture-close-denied');
    },
   };
   window.__TAURI__={window:{getCurrentWindow:()=>appWindow},core:{invoke:async name=>{
    if(name==='document_window_context')return {kind:'main',windowId:null,label:'main',scope:'main'};
    if(name.startsWith('list_'))return [];
    throw new Error('Unexpected test IPC '+name);
   }}};
  });
  if(initial.length){
   await page.goto(origin+'/build-evidence.json');
   await page.evaluate(async initial=>{
    const workspaceId='native-exit-fixture',chatId='native-exit-chat';
    const state={version:1,activeWorkspaceId:workspaceId,split:42,folders:[],models:[],runs:[],
     workspaces:[{id:workspaceId,name:'종료 복구 검수',activeChatId:chatId,
      activeDocumentId:initial.at(-1).id,documentOrder:initial.map(item=>item.id)}],
     chats:[{id:chatId,workspaceId,title:'첫 채팅',messages:[]}]};
    const db=await new Promise((resolve,reject)=>{
     const request=indexedDB.open('jueony-workspaces',1);
     request.onupgradeneeded=()=>{
      request.result.createObjectStore('state');
      request.result.createObjectStore('documents',{keyPath:'id'});
     };
     request.onsuccess=()=>resolve(request.result);
     request.onerror=()=>reject(request.error);
    });
    try {
     await new Promise((resolve,reject)=>{
      const tx=db.transaction(['state','documents'],'readwrite');
      tx.objectStore('state').put(state,'current');
      for(const item of initial)tx.objectStore('documents').put({...item,workspaceId,updatedAt:Date.now(),bytes:new Uint8Array(item.bytes)});
      tx.oncomplete=resolve;
      tx.onabort=()=>reject(tx.error);
     });
    } finally { db.close(); }
   },initial);
  }
  await ready(page);
  await run();
 } finally { page=previous;await context.close(); }
}
async function requestDesktopExit(choice) {
 await page.evaluate(()=>{void window.__testClose();});
 await page.waitForSelector('#native-exit-confirm[open]');
 await page.$$eval('#native-exit-confirm button',(buttons,text)=>buttons.find(button=>button.textContent===text).click(),choice);
}
try{
 for(let attempt=0;attempt<100;attempt++){
  if(await fetch(origin+'/api/health').then(result=>result.ok,()=>false))break;
  await delay(100);
 }
 browser=await puppeteer.launch({executablePath:process.env.JUEONY_TEST_BROWSER??'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  headless:true,args:['--no-first-run','--disable-background-networking'],defaultViewport:{width:1400,height:1000}});
 page=await browser.newPage();
 await watchPage(page);
 await scenario('closing a stalled new tab reactivates the prior document and preserves its checkpoint',async()=>{
  const existing=await active();
  const before=await existing.evaluate(()=>({revision:window.jueonyEditor.revision(),identity:window.jueonyEditor.documentIdentity()}));
  const checkpointContents=async()=>(await records()).map(({id,workspaceId,name,dirty,bytes,view})=>({id,workspaceId,name,dirty,bytes,view}));
  const checkpoints=await checkpointContents();
  stalledFrames.add(page);
  await page.click('#new-document');
  await page.waitForFunction(()=>document.querySelectorAll('.document-tab').length===2&&
   document.querySelector('.editor-frame:not([hidden])')?.contentDocument.title==='Preparing editor');
  await page.click('.document-tab-wrap.is-active .close-tab');
  await page.waitForFunction(()=>document.querySelectorAll('.document-tab').length===1&&
   document.querySelector('#app-status')?.textContent==='문서 탭이 닫혔습니다.');
  assert.equal(await active(),existing);
  assert.deepEqual(await existing.evaluate(()=>({revision:window.jueonyEditor.revision(),identity:window.jueonyEditor.documentIdentity()})),before);
  assert.deepEqual(await checkpointContents(),checkpoints);
  assert.equal(await page.$('#close-document[open]'),null);
  observations.push({stalledNewTabClosed:true,previousTabReactivated:true,checkpointContentAndViewUnchanged:true});
 });
 await scenario('dirty close cancellation preserves tab, dirty, undo, exact recovery, checkpoint and source',async()=>{const {f,record}=await prepare(),before=await capture(f);await closeChoice('cancel');assert.deepEqual(await capture(f),before);await finalDiscard(record.id);});
 for(const mode of ['sync-throw','transaction-abort'])await scenario(mode+': failed discard retains full state; edit undo redo save and final last-tab discard recover',async()=>{const {f,record}=await prepare(),before=await capture(f);await page.evaluate((mode,id)=>{const original=IDBObjectStore.prototype.delete;window.__closeDeleteFault={hits:0};IDBObjectStore.prototype.delete=function(key){if(this.name==='documents'&&key===id){window.__closeDeleteFault.hits++;if(mode==='sync-throw')throw Error('fixture-close-delete');const r=original.call(this,key);this.transaction.abort();return r;}return original.call(this,key);};window.__restoreCloseDelete=()=>IDBObjectStore.prototype.delete=original;},mode,record.id);try{await closeChoice('discard');await page.waitForFunction(()=>window.__closeDeleteFault.hits===1);assert.deepEqual(await capture(f),before);assert.match(await page.$eval('#app-status',e=>e.textContent),mode==='sync-throw'?/fixture-close-delete/:/로컬 저장에 실패/);}finally{await page.evaluate(()=>window.__restoreCloseDelete());}await edit(f,'AFTER FAILED CLOSE ');const changed=await capture(f);assert.notDeepEqual(changed.bytes,before.bytes);await command(f,'edit:undo');assert.deepEqual((await capture(f)).structure,before.structure);await command(f,'edit:redo');assert.deepEqual((await capture(f)).structure,changed.structure);assert.equal(await f.evaluate(()=>window.jueonyEditor.save()),'saved');const saved=await capture(f);assert.equal(saved.state.dirty,false);assert.notDeepEqual(saved.disk,before.disk);const d=new HwpDocument(new Uint8Array(saved.disk));try{assert.ok(d.getTextRange(0,0,0,500).includes('AFTER FAILED CLOSE'));}finally{d.free();}await edit(f,'DISCARD NEW EDIT ');await finalDiscard(record.id);observations.push({mode,failurePreservedExactState:true,undoRedo:true,saveRecovered:true,deletedCheckpointId:record.id,lastTabReplaced:true,originalBeforeFailureSha256:sha(new Uint8Array(before.disk)),savedSha256:sha(new Uint8Array(saved.disk))});});
 await scenario('password Save As removes a previous plaintext checkpoint with automatic recovery disabled',async()=>{
  const {f,record}=await prepare(), password='fixture-only-1234';
  const original=await f.evaluate(async()=>[...new Uint8Array(await(await window.__closeSource.getFile()).arrayBuffer())]);
  await saveProtected(f,password);
  for(let i=0;i<100&&(await records()).some(d=>d.id===record.id);i++)await delay(100);
  assert.equal((await records()).some(d=>d.id===record.id),false);
  const bytes=await f.evaluate(async()=>[...new Uint8Array(await(await window.jueonyEditor.fileHandle().getFile()).arrayBuffer())]);
  assert.throws(()=>new HwpDocument(new Uint8Array(bytes)));
  const protectedDoc=HwpDocument.openWithPassword(new Uint8Array(bytes),password);
 try{assert.match(protectedDoc.getTextRange(0,0,0,200),/UNSAVED CHECKPOINT/);}finally{protectedDoc.free();}
  assert.deepEqual(await f.evaluate(async()=>[...new Uint8Array(await(await window.__closeSource.getFile()).arrayBuffer())]),original);
  await edit(f,'PROTECTED UNSAVED ');await delay(1600);
  assert.equal((await records()).some(d=>d.id===record.id),false);
  await finalDiscard(record.id);
 });
 await scenario('concurrent file picks reuse one tab and a failed open removes only its provisional tab',async()=>{
  const startCount=await page.$$eval('.document-tab',tabs=>tabs.length);
  const validName='concurrent-open.hwpx', badName='damaged-open.hwpx';
  await page.evaluate(async({bytes,validName,badName})=>{
   const dir=await navigator.storage.getDirectory();
   for(const [name,data] of [[validName,bytes],[badName,[1,2,3,4]]]){
    const h=await dir.getFileHandle(name,{create:true}),w=await h.createWritable();
    await w.write(new Uint8Array(data)); await w.close();
   }
   window.__pickerName=validName;
   window.__pickedNames=[];
   window.showOpenFilePicker=async()=>{
    const name=window.__pickerName;
    window.__pickedNames.push(name);
    return [await dir.getFileHandle(name)];
   };
   const button=document.getElementById('open-document'); button.click(); button.click();
  },{bytes:fixture(),validName,badName});
  await page.waitForFunction(name=>document.querySelector('.document-tab-wrap.is-active')?.textContent.includes(name),{},validName);
  await page.waitForFunction(()=>document.getElementById('app-status')?.textContent.includes('문서를 열었습니다.'));
  assert.deepEqual(await page.evaluate(()=>window.__pickedNames),[validName,validName]);
  // Queue another open through the same action. Its error is a barrier for both earlier picks.
  const previousStatus=await page.$eval('#app-status',e=>e.textContent);
  await page.evaluate(name=>{window.__pickerName=name;document.getElementById('open-document').click();},badName);
  await page.waitForFunction((count,status)=>document.querySelectorAll('.document-tab').length===count&&
   document.getElementById('app-status').textContent!==status&&
   document.querySelector('.document-tab-wrap.is-active')?.textContent.includes('concurrent-open.hwpx'),{},
   startCount+1,previousStatus);
  assert.equal(await page.$$eval('.document-tab',tabs=>tabs.filter(t=>t.textContent.includes('concurrent-open.hwpx')).length),1);
  const saved=await records();
  assert.equal(saved.filter(d=>d.name===validName).length,1);
  assert.equal(saved.some(d=>d.name===badName),false);
  assert.equal(await (await active()).evaluate(()=>window.jueonyEditor.state().name),validName);
 });
 await scenario('desktop discard commits recovery for all tabs together and compensates both changes on IPC denial',()=>withDesktopFixture(async()=>{
   const dirtyId='native-dirty-draft';
   const clean=await active();
   await clean.waitForFunction(()=>window.jueonyEditor?.state().pageCount>0);
   assert.equal(await clean.evaluate(()=>window.jueonyEditor.state().name),'저장한 복구본.hwpx');
   await page.waitForFunction(()=>document.querySelectorAll('.document-tab').length===2);
   await delay(1750);
   const prior=await records(),cleanRecord=prior.find(item=>item.id!==dirtyId);
   assert.equal(prior.length,2);
   assert.equal(cleanRecord.dirty,false);
   assert.equal(prior.find(item=>item.id===dirtyId).dirty,true);

   await page.focus('#request-input');
   await requestDesktopExit('취소');
   await page.waitForFunction(()=>!document.getElementById('app-shell').inert&&document.activeElement.id==='request-input');
   assert.equal(await page.evaluate(()=>window.__exitCalls),0);
   assert.deepEqual(await records(),prior);

   await clean.evaluate(()=>window.jueonyEditor.focusEditor());
   const editorHasFocus=()=>document.activeElement?.contentDocument?.activeElement?.getAttribute('aria-label')==='문서 편집 입력';
   await page.waitForFunction(editorHasFocus);
   await page.evaluate(()=>{window.__holdDestroy=true;window.__refuseDestroy=true;});
   await requestDesktopExit('저장하지 않고 종료');
   await page.waitForFunction(()=>typeof window.__releaseDestroy==='function');
   const committed=await records();
   assert.deepEqual(committed.map(item=>item.id),[cleanRecord.id]);
   assert.notEqual(committed[0].checkpointToken,cleanRecord.checkpointToken);
   assert.equal(committed[0].dirty,false);
   await page.evaluate(()=>window.__releaseDestroy());
   await page.waitForFunction(()=>!document.getElementById('app-shell').inert&&
    document.getElementById('app-status').textContent.includes('fixture-close-denied'));
   await page.waitForFunction(editorHasFocus);
   assert.deepEqual(await records(),prior);
   assert.equal(await page.$$eval('.document-tab',tabs=>tabs.length),2);
   observations.push({mode:'desktop-discard-ipc-denied',cancelPreservedHostFocus:true,atomicChangesObservedBeforeIpc:true,
     exactRecoveryRollback:true,editorFocusRestored:true});
 },[
  {id:'native-dirty-draft',name:'미저장 복구본.hwpx',dirty:true,bytes:fixture()},
  {id:'native-clean-document',name:'저장한 복구본.hwpx',dirty:false,bytes:fixture()},
 ]),false);
 await scenario('desktop close bridge preserves dirty encrypted files and closes a saved encrypted file without plaintext recovery',()=>withDesktopFixture(async()=>{
   const {f,record}=await prepare();await saveProtected(f,'fixture-only-1234');
   for(let i=0;i<100&&(await records()).some(d=>d.id===record.id);i++)await delay(100);
   assert.equal((await records()).some(d=>d.id===record.id),false);
   await edit(f,'UNSAVED ENCRYPTED ');
   await requestDesktopExit('복구본을 저장하고 종료');
   await page.waitForFunction(()=>document.getElementById('app-status').textContent.includes('암호 문서'));
   assert.equal(await page.evaluate(()=>window.__exitCalls),0);
   await page.evaluate(()=>{window.__refuseDestroy=true;});
   await requestDesktopExit('저장하지 않고 종료');
   await page.waitForFunction(()=>document.getElementById('app-status').textContent.includes('fixture-close-denied'));
   assert.equal((await records()).some(d=>d.id===record.id),false);
   assert.equal(await f.evaluate(()=>window.jueonyEditor.state().dirty),true);
   await f.evaluate(()=>{window.__testSaved=window.jueonyEditor.save();});
   await f.waitForSelector('#hwp-save-password-input');
   await f.type('#hwp-save-password-input','fixture-only-1234');await f.type('#hwp-save-password-confirmation','fixture-only-1234');
   await f.click('.modal-overlay .dialog-btn-primary');
   assert.equal(await f.evaluate(()=>window.__testSaved),'saved');
   await page.evaluate(()=>{window.__refuseDestroy=false;});
   await page.evaluate(()=>window.__testClose());
   assert.equal(await page.evaluate(()=>window.__exitCalls),2);
   assert.equal((await records()).some(d=>d.id===record.id),false);
 }),false);
 await scenario('no page/console errors or external requests',()=>{assert.deepEqual(pageErrors,[]);assert.deepEqual(consoleErrors,[]);assert.deepEqual(externalRequests,[]);},false);
}finally{await writeFile(out+'/result.json',JSON.stringify({results,failures,observations,pageErrors,consoleErrors,externalRequests,engine,build,verifierSha256:sha(await readFile(new URL(import.meta.url))),note:'Real isolated browser, own OPFS source, actual workspace IDB delete faults and close UI. No production code monkeypatch beyond IDB boundary fault; no user files/OS close/Hancom.'},null,2));await browser?.close();server.kill();}if(failures.length)process.exitCode=1;
