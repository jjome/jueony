import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { mkdir, readFile, readdir, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import puppeteer from 'puppeteer-core';
import { parseDocumentToolTurn } from '../../launcher/providers/document-tool-contract.mjs';

const repo=resolve(import.meta.dirname,'../../..');
const dist=resolve(repo,process.env.JUEONY_TEST_DIST),pkg=resolve(repo,process.env.JUEONY_ENGINE_PACKAGE);
const out=resolve(repo,process.env.JUEONY_TEST_OUTPUT);
const port=Number(process.env.JUEONY_TEST_PORT??5091),providerPort=port+1;
const origin='http://127.0.0.1:'+port,providerOrigin='http://127.0.0.1:'+providerPort;
const localModelPort=process.env.JUEONY_TEST_MACRO_LOCAL_MODEL_PORT;
const testCut=process.env.JUEONY_TEST_MACRO_CUT==='1';
if(localModelPort!==undefined)assert.match(localModelPort,/^[1-9]\d{0,4}$/u);
const localModelEndpoint=localModelPort&&new URL('/v1/chat/completions','http://127.0.0.1:'+localModelPort);
const wait=ms=>new Promise(done=>setTimeout(done,ms));
await mkdir(out,{recursive:true});
const {default:init,HwpDocument}=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
await init({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
const build=JSON.parse(await readFile(resolve(dist,'build-evidence.json'),'utf8'));
const engine=JSON.parse(await readFile(resolve(pkg,'jueony-engine-build.json'),'utf8'));
assert.equal(build.engineWasmSha256,engine.wasmSha256);
const pasteLines=['비공개-붙여넣기-하나 😀','비공개-붙여넣기-둘 🗂'];
const results=[],failures=[],providerCalls=[],pageErrors=[],externalRequests=[],consoleErrors=[];
let browser,page,alterResponse=false;

const provider=createServer(async(req,res)=>{
  try{
    let raw='';for await(const chunk of req)raw+=chunk;
    const [system,user]=JSON.parse(raw).messages;
    const input=JSON.parse(user.content);
    const generation={message:'기록한 입력과 정렬을 재생했습니다.',sourceIds:[],operations:[]};
    if(input.document.revision!=='connection-test'){
      assert.deepEqual(input.references,[]);
      const cellEdit=input.document.name==='불러온 표 셀 편집 기록';
      assert(cellEdit||input.document.name==='불러온 본문 편집 기록');
      assert(input.document.nodes.every(node=>node.text==='편집 대상 문단'));
      assert.doesNotMatch(JSON.stringify(input),/업무 원문|보존할 문단|사업 원문|TES|manual-source|원본 셀|이웃 셀|결재|추가 기안|검수/u);
      for(const line of pasteLines)assert(!raw.includes(line),'Paste input is private to the editor');
      const request=JSON.parse(input.instruction.split('\n').at(-1));
      const text=request.operations.find(op=>op.kind===(cellEdit?'set_table_cell':'replace_body_text'));
      assert.match(text.text,/^\[\[RECORDED_TEXT_\d+\]\]$/u);
      if(cellEdit){
        assert.match(text.originalText,/^\[\[ORIGINAL_CELL_\d+\]\]$/u);
        assert.match(system.content,/exactly the same objects, field values, and order/);
        assert.doesNotMatch(system.content,/insert_body_paragraphs/);
        assert.deepEqual(input.document.nodes,[]);
      }
      else assert(request.operations.find(op=>op.kind==='insert_body_paragraphs')?.paragraphs.every(p=>/^\[\[RECORDED_PARAGRAPH_\d+_\d+\]\]$/u.test(p)));
      const useLocalModel=Boolean(localModelEndpoint&&!alterResponse);
      const evidence={operations:structuredClone(request.operations),altered:alterResponse,localModel:useLocalModel,
        systemCharacters:system.content.length,userCharacters:user.content.length};
      providerCalls.push(evidence);
      if(useLocalModel){
        const response=await fetch(localModelEndpoint,{method:'POST',redirect:'error',
          headers:{'Content-Type':'application/json'},body:raw,signal:AbortSignal.timeout(200_000)});
        const output=await response.text();
        evidence.modelStatus=response.status;
        if(cellEdit&&response.ok){
          try{
            const turn=parseDocumentToolTurn(JSON.parse(output).choices[0].message);
            if(turn.kind==='final')evidence.modelGeneration=turn.generation;
          }catch{}
        }
        res.writeHead(response.status,{'Content-Type':'application/json'});
        res.end(output);
        return;
      }
      if(alterResponse)text.text='[[OTHER_TEXT]]';
      generation.operations=request.operations;
    }
    res.setHeader('Content-Type','application/json');
    res.end(JSON.stringify({choices:[{message:{content:JSON.stringify(generation)}}]}));
  }catch(error){res.writeHead(500);res.end(String(error));}
});
for(const address of [origin+'/api/health',providerOrigin])assert.equal(await fetch(address).then(()=>true,()=>false),false,'test port occupied');
await new Promise((done,fail)=>provider.listen(providerPort,'127.0.0.1',done).once('error',fail));
const server=spawn(process.execPath,[process.env.JUEONY_TEST_SERVER??'apps/launcher/server.mjs'],{cwd:repo,windowsHide:true,stdio:'ignore',
  env:{...process.env,JUEONY_PORT:String(port),JUEONY_DIST:dist,JUEONY_CONNECTION_STORE:'memory'}});

function fixture(format){
  const doc=HwpDocument.createEmpty();
  try{
    doc.createBlankDocument();doc.insertText(0,0,0,'업무 원문 😀 끝');
    doc.splitParagraph(0,0,doc.getParagraphLength(0,0));doc.insertText(0,1,0,'보존할 문단');
    return format==='hwp'?doc.exportHwp():doc.exportHwpx();
  }finally{doc.free();}
}
const frame=async()=>(await page.$('.editor-frame:not([hidden])')).contentFrame();
async function open(format,bytes){
  const f=await frame();
  await f.evaluate(async(byteArray,format)=>{
    const automation=window.rhwpStudio.automation;
    if(!window.__manualMacroServices){
      automation.registerCommand({id:'ext:manual-macro-inspect',label:'검수',canExecute:()=>true,execute:s=>window.__manualMacroServices=s});
      automation.execute('ext:manual-macro-inspect');automation.unregisterCommand('ext:manual-macro-inspect');
    }
    const name='manual-source.'+format,root=await navigator.storage.getDirectory();
    const handle=await root.getFileHandle(name,{create:true}),writable=await handle.createWritable();
    await writable.write(new Uint8Array(byteArray));await writable.close();
    await window.jueonyEditor.open(new Uint8Array(byteArray),name,handle,false);
  },[...bytes],format);
  return f;
}
async function move(f,start,end=start,paragraph=0){
  await f.evaluate(({start,end,paragraph})=>{
    const input=window.__manualMacroServices.getInputHandler();
    const cursor=input.cursor,w=window.__manualMacroServices.wasm;
    cursor.clearSelection();
    const position=charOffset=>({sectionIndex:0,paragraphIndex:paragraph,charOffset:charOffset<0?w.getParagraphLength(0,paragraph):charOffset});
    cursor.moveTo(position(start));
    if(start!==end){cursor.setAnchor();cursor.moveTo(position(end));input.updateSelection();}
    input.updateCaret();input.focus();
  },{start,end,paragraph});
}
async function body(f){return f.evaluate(()=>{
  const w=window.__manualMacroServices.wasm;
  return {text:Array.from({length:w.getParagraphCount(0)},(_,p)=>w.getTextRange(0,p,0,w.getParagraphLength(0,p))),alignment:w.getParaPropertiesAt(0,0).alignment};
});}
async function moveCell(f,table,cellIndex,start=-1,end=start){
  await f.evaluate(({t,cellIndex,start,end})=>{
    const input=window.__manualMacroServices.getInputHandler(),w=window.__manualMacroServices.wasm.borrowDocumentHandle();
    const leaf={controlIndex:t.controlIdx,cellIndex,cellParaIndex:0},length=w.getCellParagraphLength(0,t.paraIdx,t.controlIdx,cellIndex,0);
    const point=offset=>({sectionIndex:0,paragraphIndex:0,parentParaIndex:t.paraIdx,...leaf,cellPath:[leaf],charOffset:offset<0?length:offset});
    input.cursor.clearSelection();input.cursor.moveTo(point(start));
    if(start!==end){input.cursor.setAnchor();input.cursor.moveTo(point(end));input.updateSelection();}
    input.updateCaret();input.focus();
  },{t:table,cellIndex,start,end});
}
const cellCursor=f=>f.evaluate(()=>{
  const cursor=window.__manualMacroServices.getInputHandler().cursor,p=cursor.getPosition();
  return {section:p.sectionIndex,paragraph:p.parentParaIndex,index:p.cellPath?.[0]?.cellIndex??p.cellIndex,offset:p.charOffset,selected:cursor.hasSelection()};
});
const revisionBytes=async f=>f.evaluate(()=>[...window.jueonyEditor.recovery().bytes]);
const button=async id=>page.click('#'+id);
const ready=()=>page.waitForFunction(()=>document.getElementById('app-status').textContent.includes('준비 완료'));
async function importRecord(path){
  await button('macro-manager');
  const selected=page.waitForFileChooser();
  await button('import-alignment-macro');
  await (await selected).accept([path]);
  await page.waitForFunction(()=>document.getElementById('alignment-macro-status').textContent.includes('기록한 편집'));
}
async function loadRecord(){
  await button('macro-manager');
  await page.$eval('#alignment-library-select',select=>select.selectedIndex=select.options.length-1);
  await button('load-alignment-record');
  await page.waitForFunction(()=>document.getElementById('alignment-macro-status').textContent.includes('기록한 편집'));
}
async function configure(){
  await button('connection-settings');await page.waitForSelector('#model-dialog[open]');await button('new-connection');
  await page.select('#config-adapter','openai-compatible');
  for(const [id,value] of [['config-label','수동 편집 검수'],['config-endpoint',providerOrigin+'/v1'],['config-model','local-macro-test'],['config-key','synthetic-macro-key']]){
    await page.$eval('#'+id,(field,next)=>{field.value=next;field.dispatchEvent(new Event('input',{bubbles:true}));},value);
  }
  await page.click('#model-form button[type=submit]');await page.waitForFunction(()=>!document.getElementById('model-dialog').open);
}

async function clipboardShortcut(key){
  const modifier=process.platform==='darwin'?'Meta':'Control';
  await page.keyboard.down(modifier);
  try{await page.keyboard.press(key);}
  finally{await page.keyboard.up(modifier);}
}

async function pastePlainText(text){
  await page.evaluate(value=>navigator.clipboard.writeText(value),text);
  await clipboardShortcut('v');
}

try{
  for(let index=0;index<100;index++){
    if(await fetch(origin+'/api/health').then(response=>response.ok,()=>false))break;
    await wait(100);
  }
  browser=await puppeteer.launch({executablePath:process.env.JUEONY_TEST_BROWSER??'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
    headless:true,userDataDir:resolve(out,'profile'),args:['--no-first-run','--disable-background-networking'],defaultViewport:{width:1400,height:1000}});
  await browser.defaultBrowserContext().overridePermissions(origin,['clipboard-sanitized-write']);
  page=await browser.newPage();page.on('pageerror',error=>pageErrors.push(String(error)));page.on('console',message=>{
    if(message.type()==='error')consoleErrors.push(message.text());
  });page.on('dialog',dialog=>dialog.accept());
  await page.setRequestInterception(true);page.on('request',request=>{
    if(request.url().startsWith(origin)||request.url().startsWith('blob:')||request.url().startsWith('data:'))void request.continue();
    else {externalRequests.push(request.url());void request.abort();}
  });
  const cdp=await page.target().createCDPSession();
  await cdp.send('Browser.setDownloadBehavior',{behavior:'allow',downloadPath:out});
  await page.goto(origin);await ready();
  await configure();
  for(const format of ['hwp','hwpx']){
    try{
      const source=fixture(format);
      let f=await open(format,source);
      const original=await body(f),originalBytes=await revisionBytes(f);
      await button('macro-manager');await button('start-alignment-macro');
      if(testCut){await move(f,7,9);await clipboardShortcut('x');}
      await move(f,-1);await page.keyboard.type(' TEST');await page.keyboard.press('Backspace');
      await move(f,0,2);await pastePlainText('사업');
      await move(f,-1);await cdp.send('Input.imeSetComposition',{text:'ㅎ',selectionStart:1,selectionEnd:1});
      await cdp.send('Input.imeSetComposition',{text:'한글',selectionStart:2,selectionEnd:2});
      await cdp.send('Input.insertText',{text:'한글'});
      assert.equal((await f.evaluate(()=>window.jueonyEditor.executeCommand('format:align-center'))).ok,true);
      await move(f,-1,-1,1);await page.keyboard.press('Enter');
      await cdp.send('Input.insertText',{text:'추가 기안'});
      await page.keyboard.press('Enter');
      const applied=await body(f);
      assert.deepEqual(applied,{text:[testCut?'사업 원문 😀 TES한글':'사업 원문 😀 끝 TES한글','보존할 문단','추가 기안',''],alignment:'center'});
      await button('macro-manager');await button('finish-alignment-macro');
      await page.waitForFunction(()=>document.getElementById('app-status').textContent.includes('본문 편집 매크로를 이 업무에 기록'));
      if(format==='hwp'){
        await button('export-alignment-macro');
        for(let index=0;index<80&&!(await readdir(out)).includes('jueony-manual-edit.json');index++)await wait(50);
        const exported=JSON.parse(await readFile(resolve(out,'jueony-manual-edit.json'),'utf8'));
        assert(exported.steps.some(step=>step.commandId==='format:align-center'));
        assert(exported.steps.some(step=>step.commandId==='edit:body-text'&&step.arguments.count===2&&step.arguments.text==='사업'));
        if(testCut)assert(exported.steps.some(step=>step.commandId==='edit:body-text'&&step.arguments.count===2&&step.arguments.text===''));
        assert.equal(exported.steps.filter(step=>step.arguments.text==='한글').length,1);
        assert(!exported.steps.some(step=>step.arguments.text==='ㅎ'));
      }
      await button('close-macros');
      if(format==='hwpx'){await page.reload();await ready();}
      f=await open(format,source);
      if(format==='hwp')await importRecord(resolve(out,'jueony-manual-edit.json'));
      else await loadRecord();
      await button('replay-alignment-macro');
      await page.waitForFunction(()=>document.getElementById('app-status').textContent.includes('본문 편집 매크로를 재생'));
      assert.deepEqual(await body(f),applied);
      assert.equal((await f.evaluate(()=>window.jueonyEditor.executeCommand('edit:undo'))).ok,true);
      assert.deepEqual(await body(f),original);
      assert.deepEqual(await revisionBytes(f),originalBytes);

      await open(format,source);
      for(const altered of [true,false]){
        alterResponse=altered;
        await loadRecord();await button('agent-alignment-macro');
        assert.equal(await page.$eval('#request-input',input=>input.value),'불러온 편집 기록 적용');
        const response=page.waitForResponse(r=>r.url()===origin+'/api/generate',{timeout:localModelEndpoint?210_000:30_000});
        await button('send-request');await response;
        await page.waitForFunction(()=>!document.getElementById('send-request').disabled);
        const error=await page.$eval('#request-error',element=>element.hidden?'':element.textContent);
        if(altered){assert.match(error,/다른 편집을 제안/u);assert.deepEqual(await revisionBytes(f),originalBytes);}
        else {assert.equal(error,'');assert.deepEqual(await body(f),applied);}
      }
      const saved=await f.evaluate(async()=>{
        const api=window.jueonyEditor,status=await api.save(),file=await api.fileHandle().getFile();
        return {status,bytes:[...new Uint8Array(await file.arrayBuffer())]};
      });
      assert.equal(saved.status,'saved');
      const reopened=new HwpDocument(new Uint8Array(saved.bytes));
      try{
        assert.equal(reopened.getSourceFormat(),format);
        assert.equal(reopened.getTextRange(0,0,0,reopened.getParagraphLength(0,0)),applied.text[0]);
        assert.equal(JSON.parse(reopened.getParaPropertiesAt(0,0)).alignment,'center');
        assert.deepEqual(Array.from({length:reopened.getParagraphCount(0)},(_,p)=>reopened.getTextRange(0,p,0,reopened.getParagraphLength(0,p))),applied.text);
      }finally{reopened.free();}
      assert.equal((await f.evaluate(()=>window.jueonyEditor.executeCommand('edit:undo'))).ok,true);
      assert.deepEqual(await revisionBytes(f),originalBytes);
      results.push({format,recordedKeyboard:true,plainTextPaste:true,...(testCut?{selectionCut:true}:{}),committedComposition:true,sectionEndParagraphs:true,replayed:format==='hwp'?'json-import':'workspace-reload',modelPlaceholder:true,originalRestored:true});
      console.log('PASS',format,'actual keyboard, IME commit, stored replay, private model exchange, save and undo');
    }catch(error){failures.push({format,message:String(error),stack:error.stack});console.error('FAIL',format,error);await page.screenshot({path:resolve(out,format+'-failure.png')});}
  }
  if(!failures.length){
    const f=await open('hwpx',fixture('hwpx'));
    await button('macro-manager');await button('start-alignment-macro');
    await f.evaluate(()=>{
      const input=window.__manualMacroServices.getInputHandler();
      input.cursor.moveTo({sectionIndex:0,paragraphIndex:0,charOffset:3});input.cursor.setAnchor();
      input.cursor.moveTo({sectionIndex:0,paragraphIndex:1,charOffset:2});input.updateSelection();input.focus();
    });
    await page.keyboard.press('Delete');
    await page.waitForFunction(()=>document.getElementById('app-status').textContent.includes('한 일반 본문 문단'));
    await button('macro-manager');
    assert.equal(await page.$eval('#finish-alignment-macro',button=>button.disabled),true);
    assert.equal(await page.$$eval('#alignment-library-select option',entries=>entries.length),2);
    await button('close-macros');
    assert.equal((await f.evaluate(()=>window.jueonyEditor.executeCommand('edit:undo'))).ok,true);
    assert.deepEqual((await body(f)).text,['업무 원문 😀 끝','보존할 문단']);
    results.push({crossParagraphRecordingRefused:true,userUndoAvailable:true});
    console.log('PASS multi-paragraph selection cancels recording and retains normal Undo');

    await open('hwpx',fixture('hwpx'));
    await button('macro-manager');await button('start-alignment-macro');
    await move(f,-1,-1,1);await pastePlainText('첫 줄\n둘째 줄\n셋째 줄\n넷째 줄');
    await page.waitForFunction(()=>document.getElementById('app-status').textContent.includes('두 줄의 일반 텍스트만'));
    assert.deepEqual((await body(f)).text,['업무 원문 😀 끝','보존할 문단첫 줄','둘째 줄','셋째 줄','넷째 줄']);
    await button('macro-manager');
    assert.equal(await page.$eval('#finish-alignment-macro',button=>button.disabled),true);
    assert.equal(await page.$$eval('#alignment-library-select option',entries=>entries.length),2);
    await button('close-macros');
    results.push({fourLinePasteApplied:true,fourLineMacroRefused:true});
    console.log('PASS pasting four lines retains the user edit and cancels recording');
  }
  for(const format of ['hwp','hwpx']){
    try{
      const source=fixture(format);
      let f=await open(format,source);
      const original=await body(f),originalBytes=await revisionBytes(f);
      const expected={...original,text:[original.text[0],original.text[1]+pasteLines[0],pasteLines[1]]};
      for(const cancel of [true,false]){
        await button('macro-manager');
        const prior=await page.$$eval('#alignment-library-select option',entries=>entries.length);
        await button('start-alignment-macro');
        await move(f,-1,-1,1);await pastePlainText(pasteLines.join('\n'));
        assert.deepEqual(await body(f),expected);
        await button('macro-manager');
        assert.equal(await page.$eval('#finish-alignment-macro',button=>button.disabled),false);
        if(cancel){
          await button('cancel-alignment-macro');
          assert.equal(await page.$$eval('#alignment-library-select option',entries=>entries.length),prior);
          assert.deepEqual(await body(f),expected);
          await button('close-macros');await open(format,source);
        }else{
          await button('finish-alignment-macro');
          await page.waitForFunction(()=>document.getElementById('app-status').textContent.includes('본문 편집 매크로를 이 업무에 기록'));
          assert.equal(await page.$$eval('#alignment-library-select option',entries=>entries.length),prior+1);
          await button('close-macros');
        }
      }
      await page.reload();await ready();
      const different=new HwpDocument(source);
      try{
        different.insertText(0,1,0,'개정 ');
        f=await open(format,format==='hwp'?different.exportHwp():different.exportHwpx());
      }finally{different.free();}
      const otherBytes=await revisionBytes(f);
      await button('macro-manager');
      await page.$eval('#alignment-library-select',select=>select.selectedIndex=select.options.length-1);
      await button('load-alignment-record');
      await page.waitForFunction(()=>document.getElementById('alignment-macro-status').textContent.includes('원본 문서와 일치'));
      assert.equal(await page.$eval('#replay-alignment-macro',button=>button.disabled),true);
      assert.deepEqual(await revisionBytes(f),otherBytes);
      await button('close-macros');
      f=await open(format,source);
      await loadRecord();await button('replay-alignment-macro');
      await page.waitForFunction(()=>document.getElementById('app-status').textContent.includes('본문 편집 매크로를 재생'));
      assert.deepEqual(await body(f),expected);
      assert.equal((await f.evaluate(()=>window.jueonyEditor.executeCommand('edit:undo'))).ok,true);
      assert.deepEqual(await body(f),original);assert.deepEqual(await revisionBytes(f),originalBytes);

      const previousCalls=providerCalls.length;
      alterResponse=false;
      await open(format,source);await loadRecord();await button('agent-alignment-macro');
      const response=page.waitForResponse(item=>item.url()===origin+'/api/generate',{timeout:localModelEndpoint?210_000:30_000});
      await button('send-request');assert.equal((await response).status(),200);
      await page.waitForFunction(()=>!document.getElementById('send-request').disabled);
      assert.equal(await page.$eval('#request-error',element=>element.hidden?'':element.textContent),'');
      assert.deepEqual(await body(f),expected);
      assert.equal(providerCalls.length,previousCalls+1);
      assert.deepEqual(providerCalls.at(-1).operations,[
        {kind:'replace_body_text',target:'s0p1',start:Array.from(original.text[1]).length,count:0,text:'[[RECORDED_TEXT_1]]'},
        {kind:'insert_body_paragraphs',after:'s0p1',paragraphs:['[[RECORDED_PARAGRAPH_2_1]]']},
      ]);
      const saved=await f.evaluate(async()=>{
        const api=window.jueonyEditor,handle=api.fileHandle();
        const status=await api.save(),file=await handle.getFile(),bytes=new Uint8Array(await file.arrayBuffer());
        await api.open(bytes,handle.name,handle,false);
        return {status,bytes:[...bytes]};
      });
      assert.equal(saved.status,'saved');assert.deepEqual(await body(f),expected);
      const reopened=new HwpDocument(new Uint8Array(saved.bytes));
      try{
        assert.equal(reopened.getSourceFormat(),format);
        assert.deepEqual(Array.from({length:reopened.getParagraphCount(0)},(_,p)=>reopened.getTextRange(0,p,0,reopened.getParagraphLength(0,p))),expected.text);
      }finally{reopened.free();}
      await writeFile(resolve(out,'two-line-paste-reopened.'+format),Uint8Array.from(saved.bytes));
      results.push({format,actualTwoLinePaste:true,recordingCancelledWithoutRevertingEdit:true,differentSourceRefused:true,
        persistedAndReloaded:true,localModel:Boolean(localModelEndpoint),bothLineValuesMasked:true,oneUndoOriginalBytes:true,savedAndReopened:true});
      console.log('PASS',format,'two-line clipboard macro, exact source, one undo, private model request and saved reopen');
    }catch(error){failures.push({format,phase:'two-line-paste',message:String(error),stack:error.stack});console.error('FAIL',format,'two-line paste',error);}
  }
  for(const format of ['hwp','hwpx']){
   try{
    const seed=HwpDocument.createEmpty();
    let source,table;
    try{
     seed.createBlankDocument();seed.insertText(0,0,0,'표 편집 기록');
     seed.splitParagraph(0,0,seed.getParagraphLength(0,0));
     table=JSON.parse(seed.createTable(0,1,0,1,2));
     seed.insertTextInCell(0,table.paraIdx,table.controlIdx,0,0,0,'원본 셀 😀');
     seed.insertTextInCell(0,table.paraIdx,table.controlIdx,1,0,0,'이웃 셀');
     source=format==='hwp'?seed.exportHwp():seed.exportHwpx();
    }finally{seed.free();}
    const f=await open(format,source),original=await revisionBytes(f);
    const canonicalSource=()=>f.evaluate(()=>[...window.jueonyEditor.manualMacroSourceBytes()]);
    const canonical=await canonicalSource();
    const readCell=()=>f.evaluate(t=>{
     const w=window.__manualMacroServices.wasm.borrowDocumentHandle();
     return [0,1].map(i=>w.getTextInCell(0,t.paraIdx,t.controlIdx,i,0,0,w.getCellParagraphLength(0,t.paraIdx,t.controlIdx,i,0)));
    },table);
    await moveCell(f,table,0);
    await button('macro-manager');await button('start-alignment-macro');
    if(testCut){await moveCell(f,table,0,4,6);await clipboardShortcut('x');}
    await moveCell(f,table,0,0,2);await pastePlainText('검수');
    await moveCell(f,table,0);
    await page.keyboard.type(' AB');await page.keyboard.press('Backspace');
    await cdp.send('Input.imeSetComposition',{text:'ㄱ',selectionStart:1,selectionEnd:1});
    await cdp.send('Input.imeSetComposition',{text:'결재',selectionStart:2,selectionEnd:2});
    await cdp.send('Input.insertText',{text:'결재'});
    const edited=[testCut?'검수 셀 A결재':'검수 셀 😀 A결재','이웃 셀'];
    assert.deepEqual(await readCell(),edited);
    await button('macro-manager');await button('finish-alignment-macro');
    await page.waitForFunction(()=>document.getElementById('app-status').textContent.includes('표 셀 편집 매크로를 이 업무에 기록'));
    await button('close-macros');await open(format,source);
    await moveCell(f,table,1,1);
    const caret=await cellCursor(f);
    assert.deepEqual(caret,{section:0,paragraph:table.paraIdx,index:1,offset:1,selected:false});
    await loadRecord();
    const replayStart=await revisionBytes(f);
    await button('replay-alignment-macro');
    await page.waitForFunction(()=>document.getElementById('app-status').textContent.includes('표 셀 편집 매크로를 재생'));
    assert.deepEqual(await readCell(),edited);
    assert.equal((await f.evaluate(()=>window.jueonyEditor.executeCommand('edit:undo'))).ok,true);
    const undone=await revisionBytes(f);
    assert(Buffer.from(undone).equals(Buffer.from(replayStart)),'undo did not restore bytes captured immediately before replay');
    assert(Buffer.from(await canonicalSource()).equals(Buffer.from(canonical)),'content changed after moving the caret and undoing replay');
    assert.deepEqual(await cellCursor(f),caret);
    for(const altered of [true,false]){
     alterResponse=altered;await open(format,source);await loadRecord();await button('agent-alignment-macro');
     const response=page.waitForResponse(r=>r.url()===origin+'/api/generate',{timeout:localModelEndpoint?210_000:30_000});
     await button('send-request');await response;
     await page.waitForFunction(()=>!document.getElementById('send-request').disabled);
     const error=await page.$eval('#request-error',e=>e.hidden?'':e.textContent);
     if(altered){assert.match(error,/다른 편집을 제안/u);assert.deepEqual(await revisionBytes(f),original);}
     else{
      assert.equal(error,'');assert.deepEqual(await readCell(),edited);
      if(localModelEndpoint){
       const evidence=providerCalls.at(-1);
       assert.equal(evidence.modelStatus,200);
       assert.deepEqual(evidence.modelGeneration?.operations,evidence.operations);
       assert.deepEqual(evidence.modelGeneration?.sourceIds,[]);
      }
     }
    }
    const saved=await f.evaluate(async()=>{const api=window.jueonyEditor;return {status:await api.save(),bytes:[...new Uint8Array(await (await api.fileHandle().getFile()).arrayBuffer())]};});
    assert.equal(saved.status,'saved');
    const reopened=new HwpDocument(new Uint8Array(saved.bytes));
    try{
     const texts=[0,1].map(i=>reopened.getTextInCell(0,table.paraIdx,table.controlIdx,i,0,0,reopened.getCellParagraphLength(0,table.paraIdx,table.controlIdx,i,0)));
     assert.deepEqual(texts,edited);
    }finally{reopened.free();}
    assert.equal((await f.evaluate(()=>window.jueonyEditor.executeCommand('edit:undo'))).ok,true);
    assert.deepEqual(await revisionBytes(f),original);
    results.push({format,manualCell:true,keyboardAndIme:true,sameCellSelection:true,plainTextPaste:true,...(testCut?{selectionCut:true}:{}),maskedOriginalAndValue:true,
     neighborPreserved:true,saved:true,originalRestored:true,undoRestoredCursor:true});
    console.log('PASS',format,'actual cell input and IME, private AI replay, save and exact undo');
   }catch(error){failures.push({format,phase:'table-cell',message:String(error),stack:error.stack});console.error('FAIL',format,'table cell',error);}
  }
  assert.deepEqual(pageErrors,[]);assert.deepEqual(consoleErrors,[]);assert.deepEqual(externalRequests,[]);
}finally{
  await writeFile(resolve(out,'result.json'),JSON.stringify({build,engine,results,failures,providerCalls,pageErrors,consoleErrors,externalRequests},null,2));
  await browser?.close();server.kill();provider.closeAllConnections();await new Promise(done=>provider.close(done));
}
if(failures.length)process.exitCode=1;
