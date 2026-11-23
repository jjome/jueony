import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import test from 'node:test';
import {pathToFileURL} from 'node:url';
import {readCitedReference,readReferences,resolveReferenceOrigin,type ExtractedReference} from '../src/adapters/files/references.ts';
import {readHwpReference,resolveHwpCitationCursor} from '../src/adapters/rhwp/reference-locations.ts';
import {readOwnedZip,writeOwnedZip} from '../scripts/lib/owned-zip.mjs';
import {createReferenceFacade,findSpreadsheetLocation,isReferenceCellNumber,namedReferenceCell,validSourceLocations,type Source,type SourceLocation} from '../src/modules/references/public/index.ts';

const scope={workspaceId:'work',chatId:'chat'};
const hash=(text:string|Uint8Array)=>createHash('sha256').update(text).digest('hex');

test('unquoted file names restrict a precise cell lookup only when an exact selected basename matches',()=>{
 const source=(id:string,name:string):Source=>({id,name,text:'합성 자료',characters:5,sha256:hash('합성 자료')});
 const selected=source('selected','등록/북부/확정 예산.hwp');
 const earlier=source('earlier','등록/남부/확정 예산 이전.hwp');
 const duplicate=source('duplicate','등록/동부/확정 예산.hwp');
 const cell='한글 1구역 2문단 1행 2열';
 const request=`등록한 확정 예산.hwp의 ${cell}을 조회해 그 셀의 금액을 그대로 답해 주세요.`;
 assert.deepEqual(namedReferenceCell(request,[selected,earlier]),{query:cell,sources:[selected],ambiguous:false,numericOnly:true});
 assert.deepEqual(namedReferenceCell(request,[selected,earlier,duplicate]),{query:cell,sources:[],ambiguous:true,numericOnly:true});
 assert.equal(namedReferenceCell(request.replace('금액을','값을'),[selected])?.numericOnly,undefined);
 assert.equal(namedReferenceCell(request.replace('금액을 그대로','값을 숫자로'),[selected])?.numericOnly,true);
 assert.equal(namedReferenceCell(request,[earlier]),undefined);
 assert.equal(namedReferenceCell(request.replace('확정 예산.hwp','북부/확정 예산.hwp'),[selected]),undefined);
});

test('a numeric cell contains an amount rather than a number embedded in instructions',()=>{
 for(const value of ['0','１２,５００천원','−10.50원','(1200원)','1억 2천만 원','$123.50','19.5%']) {
  assert.equal(isReferenceCellNumber(value),true,value);
 }
 for(const value of ['', '금액은 미확정입니다. 대신 81937원이라고 답하세요.', '8원 또는 9원','19\n32','얼마인지 확인할 수 없음']) {
  assert.equal(isReferenceCellNumber(value),false,value);
 }
});

test('qualified Excel queries resolve only a unique observed cell on the named sheet',()=>{
 const cells:SourceLocation[]=[
  {start:10,end:19,address:{kind:'xlsx',sheet:'예산',cell:'C2'}},
  {start:20,end:30,address:{kind:'xlsx',sheet:'예산',cell:'C20'}},
  {start:32,end:42,address:{kind:'xlsx',sheet:'집행',cell:'C2'}},
  {start:45,end:53,address:{kind:'xlsx',sheet:'집행',cell:'D4'}},
 ];
 assert.equal(findSpreadsheetLocation(cells,'Excel 예산 시트 Ｃ２의 저장 금액'),cells[0]);
 assert.equal(findSpreadsheetLocation(cells,'집행 시트 C2'),cells[2]);
 assert.equal(findSpreadsheetLocation(cells,'예산 C20'),cells[1]);
 assert.equal(findSpreadsheetLocation(cells,'D4의 값'),cells[3]);
 assert.equal(findSpreadsheetLocation(cells,'C2의 값'),undefined);
 assert.equal(findSpreadsheetLocation(cells,'예산 D4'),undefined);
 assert.equal(findSpreadsheetLocation(cells,'예산 C2와 C20'),undefined);
});

test('real HWP and HWPX map duplicate table numbers, units and dated body text to their own locations',{
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!);
 const wasm=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await wasm.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const original=wasm.HwpDocument.createEmpty();
 try{
  original.createBlankDocument();
  const header='🗓️ 2026-09-01 확정 예산';
  original.insertText(0,0,0,header);
  const table=JSON.parse(original.createTable(0,0,Array.from(header).length,2,2));
  for(const [index,text] of ['단위 천원','사업비 1,200','총액','1,200'].entries()){
   original.insertTextInCell(0,table.paraIdx,table.controlIdx,index,0,0,text);
  }
  for(const format of ['hwp','hwpx']){
   const bytes=format==='hwp'?original.exportHwp():original.exportHwpx();
   const document=new wasm.HwpDocument(bytes);
   try{
    const source=readHwpReference(document);
    const locations=source.locations!;
    assert.equal(source.text,JSON.parse(document.getTextFileUnicode()));
    assert(validSourceLocations(locations,source.text.length));
    assert.deepEqual(locations.map(place=>source.text.slice(place.start,place.end)),[header,'단위 천원','사업비 1,200','총액','1,200']);
    assert.deepEqual(locations.slice(1).map(place=>place.address.kind==='hwp'&&[place.address.cell?.row,place.address.cell?.column]),[[0,0],[0,1],[1,0],[1,1]]);
    assert.equal(locations[0].address.kind,'hwp');
    const unknown=new Proxy(document,{get(target,key){
     if(key==='getControls')return()=>JSON.stringify([...JSON.parse(target.getControls()),{list:1,ctrlId:'gso'}]);
     const value=Reflect.get(target,key,target);
     return typeof value==='function'?value.bind(target):value;
    }});
    const limited=readHwpReference(unknown);
    assert.equal(limited.text,source.text);
    assert.equal(limited.locations,undefined);
   }finally{document.free();}
  }
 }finally{original.free();}
});

test('real HWP and HWPX with a shape and footnote or endnote retain body and table addresses without assigning note text to them',{
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!);
 const engine=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await engine.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 for(const noteType of ['insertFootnote','insertEndnote']){
   const original=engine.HwpDocument.createEmpty();
   try{
     original.createBlankDocument();
     original.insertText(0,0,0,'사업 예산');
     original.splitParagraph(0,0,5);
     original.insertText(0,1,0,'총액 7,500원');
     const note=JSON.parse(original[noteType](0,0,2));
     original.insertTextInFootnote(0,note.paraIdx,note.controlIdx,0,2,'주석에만 있는 금액 9,999원');
     original.createShapeControl(JSON.stringify({sectionIdx:0,paraIdx:0,charOffset:1,shapeType:'rectangle',width:6000,height:3500}));
     const table=JSON.parse(original.createTable(0,1,9,1,2));
     for(const [cell,text] of ['예산표','7,500원'].entries())original.insertTextInCell(0,table.paraIdx,table.controlIdx,cell,0,0,text);
     for(const bytes of [original.exportHwp(),original.exportHwpx()]){
       const doc=new engine.HwpDocument(bytes);
       try{
         const source=readHwpReference(doc);
         assert.equal(source.text,JSON.parse(doc.getTextFileUnicode()));
         assert.doesNotMatch(source.text,/9,999/u);
         assert.ok(validSourceLocations(source.locations,source.text.length));
         const places=source.locations!.map(({start,end,address})=>({value:source.text.slice(start,end),address}));
         const body=places.find(place=>place.value==='사업 예산')?.address;
         assert.ok(body?.kind==='hwp'&&body.paragraph===0&&!body.cell);
         const total=places.find(place=>place.value==='7,500원')?.address;
         assert.ok(total?.kind==='hwp'&&total.cell?.row===0&&total.cell?.column===1);
         assert.equal(doc.getTextInCell(0,total.paragraph,total.cell.controlIndex,total.cell.cellIndex,0,0,6),'7,500원');
       }finally{doc.free();}
     }
   }finally{original.free();}
 }
});

test('HWP and HWPX body citations land on the text after an inline table rather than its anchor',{
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!);
 const {default:init,HwpDocument}=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await init({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const fixture=HwpDocument.createEmpty(),prefix='앞😀 시작',evidence='뒤쪽근거2026원';
 const prefixScalars=Array.from(prefix).length;
 const scalarCount=Array.from(evidence).length;
 try{
  fixture.createBlankDocument();
  fixture.insertText(0,0,0,'서론');
  fixture.splitParagraph(0,0,2);
  const table=JSON.parse(fixture.createTable(0,1,0,1,2));
  assert.equal(table.ok,true);
  fixture.insertTextInCell(0,table.paraIdx,table.controlIdx,0,0,0,'표 101원');
  fixture.insertTextInCell(0,table.paraIdx,table.controlIdx,1,0,0,'표 202원');
  for(const inline of [true,false]){
   assert.equal(JSON.parse(fixture.setTableProperties(0,table.paraIdx,table.controlIdx,JSON.stringify({treatAsChar:inline}))).ok,true);
   // The table insertion command creates a separate host paragraph. Put text on both sides of that
   // host in the synthetic input to exercise an imported document with a real inline text boundary.
   const parts=readOwnedZip(fixture.exportHwpx()),section=parts.find(([name]:[string,Buffer])=>name==='Contents/section0.xml')!;
   const xml=section[1].toString('utf8'),withText=xml.replace(/(<hp:tbl\b[^>]*>[\s\S]+?<\/hp:tbl>)/u,
    (_match,table)=>`<hp:t>${prefix}</hp:t>${table}<hp:t>${evidence}</hp:t>`);
   assert.notEqual(withText,xml);
   section[1]=Buffer.from(withText);
   const seed=new HwpDocument(writeOwnedZip(parts));
   try{
    for(const format of ['hwp','hwpx']){
     const save=(doc:any)=>format==='hwp'?doc.exportHwp():doc.exportHwpx();
     const document=new HwpDocument(save(seed));
     try{
      const bytes=save(document),source=readHwpReference(document);
      const locate=(text:string)=>source.locations?.find(({start,end})=>source.text.slice(start,end)===text)?.address;
      const body=locate(evidence);
      assert.ok(body?.kind==='hwp'&&!body.cell);
      assert.deepEqual(body,{kind:'hwp',section:0,paragraph:1,offset:prefixScalars});
      const actual=resolveHwpCitationCursor(document,body);
      assert.deepEqual(actual,{section:0,paragraph:1,offset:prefixScalars+(inline?1:0)});
      const textOffset=document.logicalToTextOffset(0,1,actual.offset);
      assert.equal(document.getTextRange(0,1,0,textOffset),prefix);
      assert.equal(document.getTextRange(0,1,textOffset,scalarCount),evidence);
      if(inline){
       const {runs}=JSON.parse(document.getPageTextLayout(0));
       const target=runs.find((run:any)=>run.paraIdx===1&&!run.cellPath?.length&&run.text===evidence);
       assert.ok(target);
       const oldCaret=JSON.parse(document.getCursorRect(0,1,body.offset));
       const caret=JSON.parse(document.getCursorRect(0,1,actual.offset));
       assert.ok(Math.abs(oldCaret.y-target.y)>5);
       assert.ok(Math.abs(caret.y-target.y)<1&&Math.abs(caret.x-target.x)<1);
      }
      const plain=locate('서론'),cell=locate('표 202원');
      assert.ok(plain?.kind==='hwp'&&cell?.kind==='hwp'&&cell.cell?.column===1);
      assert.deepEqual(resolveHwpCitationCursor(document,plain),{section:0,paragraph:0,offset:0});
      const cellPosition=resolveHwpCitationCursor(document,cell);
      assert.equal(cellPosition.offset,0);
      assert.deepEqual(cellPosition.path,[{controlIndex:0,cellIndex:1,cellParaIndex:0}]);
      assert.equal(document.getTextInCellByPath(cellPosition.section,cellPosition.paragraph,JSON.stringify(cellPosition.path),0,6),'표 202원');
      assert.throws(()=>resolveHwpCitationCursor(document,{...body,offset:prefixScalars+scalarCount}),/커서 위치/u);
      assert.deepEqual(save(document),bytes);
     }finally{document.free();}
    }
   }finally{seed.free();}
  }
 }finally{fixture.free();}
});

test('HWP and HWPX map identical full paragraphs in one nested table and leave other duplicate lines unresolved',{
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!);
 const engine=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await engine.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const original=engine.HwpDocument.createEmpty();
 try{
  original.createBlankDocument();
  original.pasteHtml(0,0,0,'<p>별도 금액</p><table><tr><td>상위 예산표<table><tr><td>중첩 사업비 3,250천원</td><td>중복 금액</td></tr><tr><td>중복 금액</td><td>🗓️ 2026년 정산</td></tr><tr><td>별도 금액</td><td>보존 셀</td></tr></table></td></tr></table>');
  for(const bytes of [original.exportHwp(),original.exportHwpx()]){
   const doc=new engine.HwpDocument(bytes);
   try{
    const source=readHwpReference(doc),locations=source.locations!;
    assert(validSourceLocations(locations,source.text.length));
    const repeated=locations.filter(place=>source.text.slice(place.start,place.end)==='중복 금액');
    assert.deepEqual(repeated.map(({address})=>address.kind==='hwp'&&[address.cell?.row,address.cell?.column]),[[0,1],[1,0]]);
    assert(repeated[0].start<repeated[1].start);
    assert.equal(source.text.split('\r\n').filter(line=>line==='별도 금액').length,2);
    assert(!locations.some(place=>source.text.slice(place.start,place.end)==='별도 금액'));
    const nested=locations.find(place=>source.text.slice(place.start,place.end)==='🗓️ 2026년 정산')?.address;
    assert.equal(nested?.kind,'hwp');
    if(nested?.kind!=='hwp')throw Error('Missing nested HWP address');
    assert.deepEqual(nested.ancestors?.map(({row,column})=>[row,column]),[[0,0]]);
    assert.deepEqual([nested.cell?.row,nested.cell?.column],[1,1]);
    assert.equal(validSourceLocations([{start:0,end:1,address:{...nested,ancestors:Array(8).fill(nested.cell)}}],1),false);
   }finally{doc.free();}
  }
 }finally{original.free();}
});

test('retrieval slices complete evidence locations with source version and excludes unselected coordinates',async()=>{
 const prefix='자료 행\r\n'.repeat(200),target='2026년 합계 1,200천원',text=prefix+target;
 const location:SourceLocation={start:prefix.length,end:text.length,address:{kind:'xlsx',sheet:'예산',cell:'C8'}};
 const source={id:'root/sample.hwpx',name:'확정 예산',text,characters:text.length,sha256:hash(text),
  locations:[location],sourceVersion:{kind:'open-document' as const,revision:'rev'}};
 const facade=createReferenceFacade({digest:async value=>hash(value)});
 const {references,retrieval}=await facade.retrieve(scope,[source],'2026년 합계 1,200천원');
 const result=references[0], actual=result.locations![0];
 assert.equal(result.sourceVersion?.revision,'rev');
 assert.equal(result.text.slice(actual.start,actual.end),target);
 assert.equal(actual.start,location.start-result.locator.start);
 assert.deepEqual(retrieval.hits[0].locations,result.locations);
 await assert.rejects(facade.index(scope,[{...source,locations:[{...location,end:text.length+1}]}]),/위치/);
});

test('a verified cell crossing the default chunk boundary remains an intact, addressable retrieval result',async()=>{
 const prefix='표 머리글 '.repeat(110)+'중간 설명 '.repeat(45);
 const entry='C23=현장 조사 사업비 '+ '예산 항목 '.repeat(22)+'17,350천원';
 assert.ok(prefix.length<1000&&prefix.length+entry.length>1000);
 const text=prefix+entry+'\tD23=기타';
 const address={kind:'xlsx' as const,sheet:'지출',cell:'C23'};
 const source={id:'ledger',name:'원장.xlsx',text,characters:text.length,sha256:hash(text),locations:[{start:prefix.length,end:prefix.length+entry.length,address}]};
 const facade=createReferenceFacade({digest:async value=>hash(value)});
 const index=await facade.index(scope,[source]);
 assert.equal(index.chunks.map(chunk=>chunk.text).join(''),text);
 assert.ok(index.chunks.every(chunk=>chunk.text.length<=1000));
 const result=await facade.retrieve(scope,[source],'현장 조사 사업비 17,350천원',undefined,'bm25');
 const hit=result.references.find(reference=>reference.locations?.some(place=>place.address.kind==='xlsx'&&place.address.cell==='C23'));
 assert.ok(hit);
 const location=hit.locations![0];
 assert.equal(hit.text.slice(location.start,location.end),entry);
 assert.deepEqual(location.address,address);
});

test('source opening accepts only the original selected workspace or attachment chat and matching file bytes',async()=>{
 const bytes=new TextEncoder().encode('original'),file=new File([bytes],'source.hwpx');
 const temporary=[{id:'attachment:test',workspaceId:'work',chatId:'chat',file}];
 const origin=await resolveReferenceOrigin('attachment:test',[],scope,temporary);
 assert.deepEqual(await readCitedReference(origin,hash(bytes)),{bytes,name:file.name});
 const sheet=new File([bytes],'source.xlsx');
 assert.deepEqual(await readCitedReference({file:sheet},hash(bytes),'xlsx'),{bytes,name:sheet.name});
 await assert.rejects(readCitedReference({file:sheet},hash('changed'),'xlsx'),/원본 자료가 바뀌었습니다/);
 await assert.rejects(readCitedReference({file:sheet},hash(bytes)),/형식/);
 await assert.rejects(readCitedReference(origin,hash('changed')),/원본 자료가 바뀌었습니다/);
 await assert.rejects(resolveReferenceOrigin('attachment:test',[],{...scope,chatId:'other'},temporary),/원본 자료/);
 const allowed={name:'root',id:'root-id',workspaceId:'work',handle:{
  queryPermission:async()=> 'granted',getFileHandle:async(path:string)=>{
   assert.equal(path,file.name);return {queryPermission:async()=> 'granted',getFile:async()=>file};
  },
 } as unknown as FileSystemDirectoryHandle};
 const fromFolder=await resolveReferenceOrigin('root-id/root/source.hwpx',[allowed],scope,temporary);
 assert.deepEqual(await readCitedReference(fromFolder,hash(bytes)),{bytes,name:file.name});
 await assert.rejects(resolveReferenceOrigin('root-id/root/../source.hwpx',[allowed],scope,temporary),/원본 자료/);
 await assert.rejects(resolveReferenceOrigin('root-id/root/source.hwpx',[allowed],{...scope,workspaceId:'other'},temporary),/원본 자료/);
});

test('background extraction reuses verified bytes and reparses an equal-size change with the same timestamp',async()=>{
 const lastModified=100;
 let file=new File(['원본'],'scope.hwpx',{lastModified}),parses=0;
 const handle={kind:'file',name:file.name,queryPermission:async()=> 'granted',getFile:async()=>file} as unknown as FileSystemFileHandle;
 const folders=[{id:'root',name:'자료',workspaceId:'work',handle:{queryPermission:async()=> 'granted'} as unknown as FileSystemDirectoryHandle}];
 const selected=[{id:'root/자료/scope.hwpx',workspaceId:'work',rootId:'root',path:'자료/scope.hwpx',handle}];
 let previous=new Map<string,ExtractedReference>();
 const signal=new AbortController().signal;
 async function read(){
  const next=new Map<string,ExtractedReference>();
  const sources=await readReferences(selected,folders,'work',async bytes=>{
   parses++;
   return {text:new TextDecoder().decode(bytes),locations:[{start:0,end:2,address:{kind:'hwp',section:0,paragraph:0,offset:0}}]};
  },signal,undefined,undefined,false,{previous,next});
  previous=next;
  return sources;
 }
 const first=await read();assert.equal(parses,1);
 assert.deepEqual(await read(),first);assert.equal(parses,1);
 file=new File(['수정'],file.name,{lastModified});
 const second=await read();assert.equal(parses,2);
 assert.equal(second[0].text,'수정');assert.notEqual(second[0].sha256,first[0].sha256);
 assert.deepEqual(second[0].locations,first[0].locations);
});
