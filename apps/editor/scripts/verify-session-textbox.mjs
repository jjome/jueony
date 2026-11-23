import puppeteer from 'puppeteer-core';import {spawn} from 'node:child_process';import {createHash} from 'node:crypto';import {readFile,writeFile,mkdir} from 'node:fs/promises';import {resolve} from 'node:path';import {pathToFileURL} from 'node:url';import assert from 'node:assert/strict';
const repo=resolve('.'),app=resolve(repo,'apps/editor'),dist=resolve(app,process.env.JUEONY_TEST_DIST),pkg=resolve(repo,process.env.JUEONY_ENGINE_PACKAGE),out=resolve(repo,process.env.JUEONY_TEST_OUTPUT??'build/session-textbox-browser'),port=Number(process.env.JUEONY_TEST_PORT??4405),origin='http://127.0.0.1:'+port;await mkdir(out,{recursive:true});if(await fetch(origin+'/api/health').then(()=>true,()=>false))throw new Error('Test port occupied');
const testedBuild=JSON.parse(await readFile(resolve(dist,'build-evidence.json'),'utf8'));
const wasm=await readFile(resolve(pkg,'rhwp_bg.wasm'));assert.equal(createHash('sha256').update(wasm).digest('hex'),testedBuild.engineWasmSha256);
const {default:init,HwpDocument}=await import(pathToFileURL(resolve(pkg,'rhwp.js')));await init({module_or_path:wasm});const j=v=>typeof v==='string'?JSON.parse(v):v,delay=ms=>new Promise(r=>setTimeout(r,ms));
const server=spawn(process.execPath,['apps/launcher/server.mjs'],{cwd:repo,windowsHide:true,stdio:'ignore',env:{...process.env,JUEONY_PORT:String(port),JUEONY_DIST:dist,JUEONY_CONNECTION_STORE:'memory'}});let browser,page;const results=[],failures=[],pageErrors=[],consoleErrors=[],externalRequests=[];
let fileSequence=0;
const active=async()=>await(await page.$('.editor-frame:not([hidden])')).contentFrame();
async function services(){const f=await active();await f.evaluate(()=>{if(window.__textboxServices)return;const a=window.rhwpStudio.automation;a.registerCommand({id:'ext:textbox-inspect',label:'검수',canExecute:()=>true,execute:s=>window.__textboxServices=s});a.execute('ext:textbox-inspect');a.unregisterCommand('ext:textbox-inspect');});return f;}
const ready=()=>page.waitForFunction(()=>document.getElementById('app-status')?.textContent.includes('준비 완료'),{timeout:90000});
function cellTextBoxFixture(){
 const d=HwpDocument.createEmpty();
 d.createBlankDocument();
 d.insertText(0,0,0,'기준 본문');
 const bodyLength=d.getParagraphLength(0,0);
 d.splitParagraph(0,0,bodyLength);
 const table=j(d.createTable(0,1,0,1,2));
 const box=j(d.createShapeControl(JSON.stringify({sectionIdx:0,paraIdx:0,charOffset:bodyLength,shapeType:'textbox',
  width:8000,height:6500,treatAsChar:true})));
 d.insertTextInCell(0,box.paraIdx,box.controlIdx,0,0,0,'가😀나 글상자 내용');
 d.splitParagraphInCell(0,box.paraIdx,box.controlIdx,0,0,3);
 d.applyCharFormatInCell(0,box.paraIdx,box.controlIdx,0,1,1,2,'{"bold":true}');
 assert.equal(j(d.copyControl(0,box.paraIdx,'[]',box.controlIdx)).ok,true);
 for(const cellIndex of [0,1]){
  d.insertTextInCell(0,table.paraIdx,table.controlIdx,cellIndex,0,0,'같은 셀 본문');
  d.splitParagraphInCell(0,table.paraIdx,table.controlIdx,cellIndex,0,d.getCellParagraphLength(0,table.paraIdx,table.controlIdx,cellIndex,0));
  const path=JSON.stringify([{controlIndex:table.controlIdx,cellIndex,cellParaIndex:1}]);
  assert.equal(j(d.pasteInternalInCellByPath(0,table.paraIdx,path,0)).ok,true);
 }
 assert.equal(j(d.deleteShapeControl(0,box.paraIdx,box.controlIdx)).ok,true);
 return d;
}
function fixture(mode='plain'){if(mode==='cell-textbox')return cellTextBoxFixture();const d=HwpDocument.createEmpty();d.createBlankDocument();d.insertText(0,0,0,'기준 본문');d.splitParagraph(0,0,d.getParagraphLength(0,0));d.createShapeControl(JSON.stringify({sectionIdx:0,paraIdx:1,charOffset:0,shapeType:'textbox',width:18000,height:10000,horzOffset:20000,vertOffset:24000}));d.insertTextInCell(0,1,0,0,0,0,'가😀나 글상자 내용');d.splitParagraphInCell(0,1,0,0,0,3);d.applyCharFormatInCell(0,1,0,0,1,1,2,'{"bold":true}');if(mode==='caption')d.setShapeProperties(0,1,0,'{"hasCaption":true,"captionText":"제목"}');if(mode==='rotation')d.setShapeProperties(0,1,0,'{"rotationAngle":30}');if(mode==='field')d.insertClickHereFieldInCell(0,1,0,0,0,0,true,'필드','','입력',true);if(mode==='group'){d.createShapeControl(JSON.stringify({sectionIdx:0,paraIdx:1,charOffset:0,shapeType:'ellipse',width:4000,height:3000}));d.groupShapes(JSON.stringify({sectionIdx:0,targets:j(d.getObjects()).map(o=>({paraIdx:o.para,controlIdx:o.controlIndex}))}));}return d;}
async function open(mode='plain',ext='hwpx'){const d=fixture(mode),bytes=[...d[ext==='hwp'?'exportHwp':'exportHwpx']()];d.free();const f=await services(),name='textbox-state-'+(++fileSequence)+'.'+ext;await f.waitForFunction(()=>!window.jueonyEditor.busy(),{timeout:30000});await f.evaluate(async(bytes,name)=>{const root=await navigator.storage.getDirectory(),h=await root.getFileHandle(name,{create:true}),w=await h.createWritable();await w.write(new Uint8Array(bytes));await w.close();for(let i=0;window.jueonyEditor.busy()&&i<300;i++)await new Promise(resolve=>setTimeout(resolve,100));await window.jueonyEditor.open(new Uint8Array(bytes),name,h,false);},bytes,name);// Observe this exact UI save promise and shell checkpoint, never an old status message.
 await f.evaluate(name=>{const api=window.jueonyEditor,save=api.save;window.__textboxSaveReceipt=null;window.__restoreTextboxSave=()=>api.save=save;api.save=async(...args)=>{const result=await save.apply(api,args);window.__textboxSaveReceipt={name,result};return result;};},name);
 try{await page.click('#save-document');await f.waitForFunction(name=>window.__textboxSaveReceipt?.name===name&&window.__textboxSaveReceipt.result==='saved'&&!window.jueonyEditor.busy(),{timeout:30000},name);await waitStored(name,false);}finally{await f.evaluate(()=>window.__restoreTextboxSave());}return f;}
async function waitStored(name,dirty,bookmark){
 await page.waitForFunction(async ({name,dirty,bookmark})=>{
  const db=await new Promise((resolve,reject)=>{
   const request=indexedDB.open('jueony-workspaces',1);
   request.onsuccess=()=>resolve(request.result);
   request.onerror=()=>reject(request.error);
  });
  try{
   return await new Promise((resolve,reject)=>{
    const request=db.transaction('documents').objectStore('documents').getAll();
    request.onsuccess=()=>resolve(request.result.some(document=>document.name===name&&document.dirty===dirty
     &&document.bytes?.byteLength>0&&(!bookmark||JSON.stringify(document.view?.cursor)===JSON.stringify(bookmark))));
    request.onerror=()=>reject(request.error);
   });
  }finally{db.close();}
 },{timeout:30000,polling:100},{name,dirty,bookmark});
}
async function select(f,reverse=false,caret=false){return f.evaluate((reverse,caret)=>{const ih=window.__textboxServices.getInputHandler(),c=ih.cursor,p=(para,offset)=>({sectionIndex:0,parentParaIndex:1,controlIndex:0,cellIndex:0,cellParaIndex:para,paragraphIndex:para,charOffset:offset,isTextBox:true,cellPath:[{controlIndex:0,cellIndex:0,cellParaIndex:para}]});c.clearSelection();if(!caret){c.moveTo(reverse?p(1,3):p(0,1));c.setAnchor();}c.moveTo(reverse?p(0,1):p(1,3));ih.updateCaret();return window.jueonyEditor.captureDocumentView();},reverse,caret);}
async function selectCellTextBox(f,mode){
 return f.evaluate(mode=>{
  const ih=window.__textboxServices.getInputHandler();
  const document=ih.wasm.borrowDocumentHandle();
  const {lists}=JSON.parse(document.getCursorModel());
  const cell=lists.find(item=>item.hostListId===0&&item.isCell&&item.cellIndex===1);
  const box=lists.find(item=>item.hostListId===cell?.listId&&item.hostPara===1&&!item.isCell);
  if(!cell||!box)throw new Error('Missing table cell or textbox');
  const point=(paragraph,offset)=>{
   const path=[{controlIndex:cell.controlIndex,cellIndex:1,cellParaIndex:1},
    {controlIndex:box.controlIndex,cellIndex:0,cellParaIndex:paragraph}];
   const rect=JSON.parse(document.getCursorRectByPath(0,cell.hostPara,JSON.stringify(path),offset));
   const hit=JSON.parse(document.hitTest(rect.pageIndex,rect.x+0.15,rect.y+rect.height/2));
   if(!hit.isTextBox||JSON.stringify(hit.cellPath)!==JSON.stringify(path)||hit.charOffset!==offset)
    throw new Error('Mismatched textbox hit '+JSON.stringify(hit));
   return hit;
  };
  const cursor=ih.cursor;
  cursor.clearSelection();
  if(mode!=='caret'){cursor.moveToHit(mode==='reverse'?point(1,3):point(0,1));cursor.setAnchor();}
  cursor.moveToHit(mode==='reverse'?point(0,1):point(1,3));
  ih.updateCaret();
  return window.jueonyEditor.captureDocumentView();
 },mode);
}
const state=async f=>{await f.waitForFunction(()=>!window.jueonyEditor.busy(),{timeout:30000});return f.evaluate(()=>({bytes:[...window.jueonyEditor.recovery().bytes],dirty:window.jueonyEditor.state().dirty,position:window.__textboxServices.getInputHandler().getCursorPosition(),view:window.jueonyEditor.captureDocumentView(),rect:window.__textboxServices.getInputHandler().cursor.getRect()}));};
async function scenario(name,run){if(process.env.JUEONY_TEST_SCENARIO&&!name.includes(process.env.JUEONY_TEST_SCENARIO))return;try{await run();results.push(name);console.log('PASS',name);}catch(e){failures.push({name,error:String(e),stack:e.stack});console.error('FAIL',name,e);await page?.screenshot({path:resolve(out,'failure-'+failures.length+'.png')}).catch(()=>{});}}
try{
 for(let i=0;i<100;i++){if(await fetch(origin+'/api/health').then(r=>r.ok,()=>false))break;await delay(100);}
 browser=await puppeteer.launch({executablePath:process.env.JUEONY_TEST_BROWSER??'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true,args:['--no-first-run','--disable-background-networking'],defaultViewport:{width:1400,height:1000}});page=await browser.newPage();page.on('dialog',d=>void(d.type()==='beforeunload'?d.accept():d.dismiss()));page.on('pageerror',e=>pageErrors.push(String(e)));page.on('console',m=>{if(m.type()==='error')consoleErrors.push(m.text());});await page.setRequestInterception(true);page.on('request',r=>{if(!r.url().startsWith(origin)&&!r.url().startsWith('data:')&&!r.url().startsWith('blob:')){externalRequests.push(r.url());void r.abort();}else void r.continue();});await page.goto(origin);await ready();
 for(const ext of ['hwpx','hwp'])await scenario(ext+': actual session caret and forward/backward selection restore without bytes/dirty/focus changes',async()=>{const f=await open('plain',ext);for(const mode of ['caret','forward','reverse']){const saved=await select(f,mode==='reverse',mode==='caret');assert.equal(saved.cursor?.kind,'textbox',JSON.stringify(saved));assert.equal(saved.cursor.caret.paragraph,mode==='reverse'?0:1);assert.equal(!!saved.cursor.anchor,mode!=='caret');const before=await state(f);await f.evaluate(()=>{const ih=window.__textboxServices.getInputHandler();ih.cursor.clearSelection();ih.cursor.moveTo({sectionIndex:0,paragraphIndex:0,charOffset:0});ih.updateCaret();});await page.focus('#request-input');await f.evaluate(v=>window.jueonyEditor.restoreDocumentView(v),saved);const after=await state(f);assert.deepEqual(after.view.cursor,saved.cursor);assert.deepEqual(after.bytes,before.bytes);assert.equal(after.dirty,before.dirty);assert.deepEqual(after.rect,before.rect);assert.equal(await page.$eval('#request-input',e=>document.activeElement===e),true);const rect=await f.evaluate(()=>window.__textboxServices.getInputHandler().cursor.getRect());assert.ok(rect?.height>0);await page.screenshot({path:resolve(out,ext+'-'+mode+'.png')});}});
 for(const ext of ['hwpx','hwp'])await scenario(ext+': rotated textbox reverse selection restores exact story path and geometry',async()=>{const f=await open('rotation',ext),saved=await select(f,true),before=await state(f);assert.equal(saved.cursor?.kind,'textbox',JSON.stringify(saved));await f.evaluate(()=>{const ih=window.__textboxServices.getInputHandler();ih.cursor.clearSelection();ih.cursor.moveTo({sectionIndex:0,paragraphIndex:0,charOffset:0});ih.updateCaret();});await f.evaluate(v=>window.jueonyEditor.restoreDocumentView(v),saved);const after=await state(f);assert.deepEqual(after.view.cursor,saved.cursor);assert.deepEqual(after.position,before.position);assert.deepEqual(after.rect,before.rect);assert.deepEqual(after.bytes,before.bytes);assert.equal(after.dirty,before.dirty);});
 for(const ext of ['hwpx','hwp'])await scenario(ext+': captioned textbox body restores its reverse selection with the caption kept separate',async()=>{
  const f=await open('caption',ext),saved=await select(f,true),before=await state(f);
  assert.equal(saved.cursor?.kind,'textbox');
  assert.equal(saved.cursor.anchor.paragraph,1);
  assert.equal(saved.cursor.caret.paragraph,0);
  assert.ok(before.rect?.height>0);
  const captionViews=await f.evaluate(()=>{
   const {cursor,wasm}=window.__textboxServices.getInputHandler();
   const {lists}=JSON.parse(wasm.borrowDocumentHandle().getCursorModel());
   const caption=lists.find(l=>l.hostListId===0&&l.sectionIndex===0&&l.hostPara===1&&l.controlIndex===0&&l.cellIndex===1);
   if(!caption)throw new Error('Native caption slot unavailable');
   const cursorRect=cursor.getRect();
   return [caption.cellIndex,65534].map(cellIndex=>{
    cursor.clearSelection();
    cursor.moveToHit({sectionIndex:0,paragraphIndex:0,charOffset:1,parentParaIndex:1,controlIndex:0,cellIndex,cellParaIndex:0,
     isTextBox:true,cellPath:[{controlIndex:0,cellIndex,cellParaIndex:0}],cursorRect});
    return window.jueonyEditor.captureDocumentView();
   });
  });
  for(const view of captionViews)assert.notEqual(view.cursor?.kind,'textbox');
  await page.focus('#request-input');
  await f.evaluate(v=>window.jueonyEditor.restoreDocumentView(v),saved);
  const after=await state(f);
  assert.deepEqual(after.view.cursor,saved.cursor);
  assert.deepEqual(after.position,before.position);
  assert.deepEqual(after.rect,before.rect);
  assert.deepEqual(after.bytes,before.bytes);
  assert.equal(after.dirty,before.dirty);
  assert.equal(await page.$eval('#request-input',e=>e===document.activeElement),true);
 });
 await scenario('textbox selection persists through actual workspace reload and document-tab switching',async()=>{let f=await open();const saved=await select(f,true),before=await state(f);await delay(2000);await page.reload();await ready();f=await services();await delay(400);assert.deepEqual((await state(f)).view.cursor,saved.cursor);assert.deepEqual((await state(f)).bytes,before.bytes);const selected=await page.$eval('.document-tab[aria-selected=true]',e=>Array.from(document.querySelectorAll('.document-tab')).indexOf(e));await page.click('#new-document');await page.waitForFunction(()=>document.querySelector('.document-tab[aria-selected=true]')?.textContent!=='문서 준비 중…');await page.click(`.document-tab-wrap:nth-child(${selected+1}) .document-tab`);f=await services();await delay(400);assert.deepEqual((await state(f)).view.cursor,saved.cursor);});
 for(const ext of ['hwpx','hwp'])await scenario(ext+': table cell textbox restores exact caret and selection and rejects a sibling address',async()=>{
  const f=await open('cell-textbox',ext);
  for(const mode of ['caret','forward','reverse']){
   const saved=await selectCellTextBox(f,mode),before=await state(f);
   assert.equal(saved.cursor?.kind,'cell-textbox');
   assert.deepEqual(saved.cursor.hostCell,{controlIndex:0,cellIndex:1,cellParaIndex:1});
   assert.equal(saved.cursor.caret.paragraph,mode==='reverse'?0:1);
   assert.equal(!!saved.cursor.anchor,mode!=='caret');
   const body=await f.evaluate(()=>{
    const ih=window.__textboxServices.getInputHandler();
    ih.cursor.clearSelection();
    ih.cursor.moveTo({sectionIndex:0,paragraphIndex:0,charOffset:1});
    ih.updateCaret();
    return ih.getCursorPosition();
   });
   const sibling=structuredClone(saved);
   sibling.cursor.hostCell.cellIndex=0;
   await f.evaluate(v=>window.jueonyEditor.restoreDocumentView(v),sibling);
   assert.deepEqual((await state(f)).position,body);
   await page.focus('#request-input');
   await f.evaluate(v=>window.jueonyEditor.restoreDocumentView(v),saved);
   const after=await state(f);
   assert.deepEqual(after.view.cursor,saved.cursor);
   assert.deepEqual(after.position.cellPath,before.position.cellPath);
   assert.equal(after.position.charOffset,before.position.charOffset);
   assert.equal(after.rect?.x,before.rect?.x);
   assert.equal(after.rect?.y,before.rect?.y);
   assert.deepEqual(after.bytes,before.bytes);
   assert.equal(after.dirty,before.dirty);
   assert.equal(await page.$eval('#request-input',e=>e===document.activeElement),true);
  }
 });
 for(const ext of ['hwpx','hwp'])await scenario(ext+': table cell textbox selection persists through workspace reload and tab switching',async()=>{
  let f=await open('cell-textbox',ext);
  const saved=await selectCellTextBox(f,'reverse'),before=await state(f);
  assert.equal(saved.cursor?.kind,'cell-textbox');
  const name=await f.evaluate(()=>window.jueonyEditor.state().name);
  await waitStored(name,false,saved.cursor);
  await page.reload();
  await ready();
  f=await services();
  const waitRestored=frame=>frame.waitForFunction(bookmark=>
   JSON.stringify(window.jueonyEditor?.captureDocumentView().cursor)===JSON.stringify(bookmark),
  {timeout:30000},saved.cursor);
  await waitRestored(f);
  assert.deepEqual((await state(f)).bytes,before.bytes);
  const selected=await page.$eval('.document-tab[aria-selected=true]',e=>Array.from(document.querySelectorAll('.document-tab')).indexOf(e));
  await page.click('#new-document');
  await page.waitForFunction(()=>document.querySelector('.document-tab[aria-selected=true]')?.textContent!=='문서 준비 중…');
  await page.click(`.document-tab-wrap:nth-child(${selected+1}) .document-tab`);
  await waitRestored(await services());
 });
 await scenario('Chrome IME edits in unsaved textbox retain bytes, dirty flag and Unicode caret after restart',async()=>{
  let f=await open();
  await page.bringToFront();
  await f.click('#editor-area');
  await select(f,false,true);
  await f.evaluate(()=>window.jueonyEditor.focusEditor());
  await f.waitForFunction(()=>{
   const input=window.__textboxServices.getInputHandler();
   return input.active&&document.activeElement===input.textarea;
  });
  const before=await state(f);
  const input=await page.createCDPSession();
  try{
   await input.send('Input.imeSetComposition',{text:'추가',selectionStart:2,selectionEnd:2});
   await input.send('Input.insertText',{text:'추가'});
   await f.waitForFunction(()=>window.jueonyEditor.state().dirty);
  }finally{await input.detach();}
  const changed=await state(f);
  assert.notDeepEqual(changed.bytes,before.bytes);assert.equal(changed.view.cursor?.kind,'textbox');
  const expectedName=await f.evaluate(()=>window.jueonyEditor.state().name);
  await page.waitForFunction(async expectedName=>{
   const db=await new Promise((resolve,reject)=>{const r=indexedDB.open('jueony-workspaces',1);r.onsuccess=()=>resolve(r.result);r.onerror=()=>reject(r.error);});
   try{return await new Promise((resolve,reject)=>{const r=db.transaction('documents').objectStore('documents').getAll();r.onsuccess=()=>resolve(r.result.some(d=>d.name===expectedName&&d.dirty===true&&d.view?.cursor?.kind==='textbox'));r.onerror=()=>reject(r.error);});}
   finally{db.close();}
  },{timeout:30000,polling:250},expectedName);
  await page.reload();await ready();f=await services();await delay(400);
  const restored=await state(f);
  assert.equal(restored.dirty,true);assert.deepEqual(restored.bytes,changed.bytes);assert.deepEqual(restored.view.cursor,changed.view.cursor);
 });
 await scenario('equal-length text, paragraph/character style and box identity edits refuse old selection',async()=>{for(const mode of ['text','paragraph','characters','shape','rotation','identity']){const f=await open(),saved=await select(f);const r=await f.evaluate(async(saved,mode)=>{const ih=window.__textboxServices.getInputHandler(),d=ih.wasm.borrowDocumentHandle();if(mode==='text'){d.deleteTextInCell(0,1,0,0,0,0,1);d.insertTextInCell(0,1,0,0,0,0,'변');}if(mode==='paragraph')d.applyParaFormatInCell(0,1,0,0,0,'{"alignment":"right"}');if(mode==='characters')d.applyCharFormatInCell(0,1,0,0,0,0,1,'{"italic":true}');if(mode==='shape')d.setShapeProperties(0,1,0,'{"width":21000}');if(mode==='rotation')d.setShapeProperties(0,1,0,'{"rotationAngle":30}');if(mode==='identity'){d.deleteShapeControl(0,1,0);d.createShapeControl(JSON.stringify({sectionIdx:0,paraIdx:1,charOffset:0,shapeType:'textbox',width:18000,height:10000}));}ih.cursor.clearSelection();ih.cursor.moveTo({sectionIndex:0,paragraphIndex:0,charOffset:1});ih.updateCaret();const bytes=[...d.exportHwpx()];await window.jueonyEditor.restoreDocumentView(saved);return {bytes,afterBytes:[...d.exportHwpx()],position:ih.cursor.getPosition()};},saved,mode);assert.deepEqual(r.afterBytes,r.bytes,mode);assert.equal(r.position.parentParaIndex,undefined,mode);assert.equal(r.position.charOffset,1,mode);}});
 await scenario('wrong paths and fingerprints leave safe body cursor unchanged; unknown saved kind never activates another object',async()=>{const f=await open(),saved=await select(f);for(const mode of ['control','parent','story','hash','kind']){const v=structuredClone(saved);if(mode==='control')v.cursor.control=999;if(mode==='parent')v.cursor.focus.caret.paragraph=999;if(mode==='story')v.cursor.caret.paragraph=999;if(mode==='hash')v.cursor.storyFingerprint='f'.repeat(64);if(mode==='kind')v.cursor.kind='future-textbox';await f.evaluate(()=>{const ih=window.__textboxServices.getInputHandler();ih.cursor.clearSelection();ih.cursor.moveTo({sectionIndex:0,paragraphIndex:0,charOffset:1});ih.updateCaret();});const before=await state(f);await f.evaluate(v=>window.jueonyEditor.restoreDocumentView(v),v);assert.deepEqual((await state(f)).position,before.position,mode);}});
 await scenario('group/field/locked/unknown-protection stories never persist as plain textbox',async()=>{for(const mode of ['group','field','locked','missing-lock','unknown-align','missing-align']){const f=await open(['locked','missing-lock','unknown-align','missing-align'].includes(mode)?'plain':mode);if(['unknown-align','missing-align'].includes(mode))await f.evaluate(mode=>{const d=window.__textboxServices.wasm.borrowDocumentHandle(),props=d.getShapeProperties.bind(d);d.getShapeProperties=(...a)=>{const p=JSON.parse(props(...a));p.tbVerticalAlignKnown=mode==='unknown-align'?false:undefined;return JSON.stringify(p);};window.__restoreTextboxFlags=()=>d.getShapeProperties=props;},mode);if(['locked','missing-lock'].includes(mode))await f.evaluate(mode=>{const d=window.__textboxServices.wasm.borrowDocumentHandle(),fn=d.getControls.bind(d);d.getControls=()=>JSON.stringify(JSON.parse(fn()).map(c=>c.ctrlId==='gso'?{...c,props:{...c.props,Lock:mode==='locked'?1:undefined}}:c));window.__restoreTextboxFlags=()=>d.getControls=fn;},mode);try{const view=await select(f);assert.notEqual(view.cursor?.kind,'textbox',mode);}finally{if(['locked','missing-lock','unknown-align','missing-align'].includes(mode))await f.evaluate(()=>window.__restoreTextboxFlags());}}});
 await scenario('user input during asynchronous view settle retains its new body caret and cancels stale restore',async()=>{const f=await open(),saved=await select(f);const r=await f.evaluate(async saved=>{const ih=window.__textboxServices.getInputHandler();ih.cursor.clearSelection();ih.cursor.moveTo({sectionIndex:0,paragraphIndex:0,charOffset:1});ih.updateCaret();const pending=window.jueonyEditor.restoreDocumentView(saved);document.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',code:'ArrowRight',bubbles:true}));return {status:await pending,position:ih.cursor.getPosition()};},saved);assert.equal(r.status,'ignored');assert.equal(r.position.parentParaIndex,undefined);});
 assert.deepEqual(JSON.parse(await readFile(resolve(dist,'build-evidence.json'),'utf8')),testedBuild,'Built artifact changed during verification');assert.deepEqual(pageErrors,[]);assert.deepEqual(consoleErrors,[]);assert.deepEqual(externalRequests,[]);
}finally{await writeFile(resolve(out,'result.json'),JSON.stringify({results,failures,pageErrors,consoleErrors,externalRequests,build:testedBuild,note:'Actual Session facade, workspace restart/tab switching, cursor/selection/geometry/focus and failure checks. Root Rectangle textbox bodies and plain rectangular textboxes in a single body table cell. Hancom comparison NOT_RUN.'},null,2));await browser?.close();server.kill();}if(failures.length)process.exitCode=1;
