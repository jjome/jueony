import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {readStructure} from '../src/adapters/rhwp/structure.ts';
import {executeDocumentOperations} from '../src/adapters/rhwp/execute.ts';
import {verifyPreservedExport} from '../src/adapters/rhwp/preservation.ts';
import {readOwnedZip,writeOwnedZip} from '../scripts/lib/owned-zip.mjs';
import {assertTwoPageRepeatedTitleLayout,readVerifiedRepeatedTitleBodyRowDeletion,readVerifiedTitleMergeDeletion} from '../src/adapters/rhwp/title-merge-deletion-source.ts';
import {assertFirstRepeatedTitleRowLayout,assertLastRepeatedTitleInsertionLayout,readVerifiedFirstRepeatedTitleRow,readVerifiedLastRepeatedTitleRowInsertion} from '../src/adapters/rhwp/first-repeated-title-row.ts';
import {commitGeneration,type RunOptions} from '../src/modules/agent/application/run-once.ts';
import {validateEditOperations,type EditOp,type Snapshot} from '../src/modules/document/public/index.ts';

const pkg=process.env.JUEONY_ENGINE_PACKAGE??fileURLToPath(new URL('../node_modules/@rhwp/core/',import.meta.url));
const {default:init,HwpDocument}=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
await init({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
const base=[0,1,0] as const,target='s0p1t0',columns=3,headerRows=2;
const parsed=(value:any)=>typeof value==='string'?JSON.parse(value):value;
const bytes=(doc:any,format:string):Uint8Array=>format==='hwp'?doc.exportHwp():doc.exportHwpx();
const ok=(value:any)=>assert.equal(parsed(value)?.ok,true);

function fixture(format:string,rows=5,lastRowSpansPage=false){
 const source=HwpDocument.createEmpty();
 try{
  source.createBlankDocument();source.insertText(0,0,0,'표 앞 본문');source.splitParagraph(0,0,6);source.createTable(...base,rows,columns);
  for(let index=0;index<rows*columns;index++){
   const row=Math.floor(index/columns),column=index%columns;
   const height=lastRowSpansPage?(row===rows-1?36000:3500):4200+row*300;
   ok(source.setCellProperties(...base,index,JSON.stringify({width:[6000,7000,8000][column],height,isHeader:row<headerRows})));
   source.insertTextInCell(...base,index,0,0,(row<headerRows?'제목':'본문')+row+'-'+column);
  }
  ok(source.setTableProperties(...base,JSON.stringify({pageBreak:2,repeatHeader:true})));
  return new HwpDocument(bytes(source,format));
 }finally{source.free();}
}
function snapshot(doc:any,format:string,revision='n007-'+format):Snapshot{
 return{name:'반복제목.'+format,revision,nodes:[],limitations:[],structure:readStructure(doc)};
}
function rowTexts(doc:any){
 const table=readStructure(doc).tables[0];
 return Array.from({length:table.rows},(_,row)=>table.cells.find(cell=>cell.row===row&&cell.column===0)?.text);
}
function assertHeading(doc:any,expectedRows:number,expectedHeaderRows:number){
 const table=readStructure(doc).tables[0];
 assert.equal(table.rows,expectedRows);assert.equal(table.headerRows,expectedHeaderRows);
 assert.deepEqual(table.pagination,{mode:'row',repeatHeader:true});
 assert.ok(table.cells.every(cell=>cell.properties.isHeader===(cell.row<expectedHeaderRows)));
 return table;
}
function roundtrip(doc:any,format:string,edit:()=>void,verify:(doc:any)=>void){
 const before=bytes(doc,format),undo=doc.saveSnapshot();
 try{
  edit();verify(doc);const after=bytes(doc,format),redo=doc.saveSnapshot(),copy=new HwpDocument(after);
  try{verify(copy);assert.deepEqual(readStructure(copy).tables[0],readStructure(doc).tables[0]);
   doc.restoreSnapshot(undo);assert.deepEqual(bytes(doc,format),before);
   doc.restoreSnapshot(redo);assert.deepEqual(bytes(doc,format),after);
  }finally{copy.free();doc.discardSnapshot(redo);}
 }finally{doc.discardSnapshot(undo);}
}

for(const format of ['hwp','hwpx'])test(format+' strict first title operations retain the complete one- or two-page table',()=>{
 for(const rows of [5,15,17])for(const action of ['insert','delete'] as const){
  const doc=fixture(format,rows);
  try{
   const pages=rows===5?1:2,initial=snapshot(doc,format);
   assert.deepEqual(readVerifiedFirstRepeatedTitleRow(doc,initial),{[target]:{headerRows,pages}});
   const base={...initial,firstRepeatedTitleRow:{target,action,pages}} as const;
   const operation:EditOp=action==='delete'?{kind:'delete_table_row',target,index:0}:
    {kind:'insert_table_row',target,index:0,values:['검토','승인','완료']};
   const edit=()=>executeDocumentOperations(doc,base,[operation]);
   if(rows===17&&action==='insert'){
    const before=bytes(doc,format);
    assert.throws(edit,/원래 쪽 수/);
    assert.deepEqual(bytes(doc,format),before);
   }else{
    const delta=action==='insert'?1:-1;
    roundtrip(doc,format,edit,current=>{
     const table=assertHeading(current,rows+delta,headerRows+delta);
     assert.equal(assertFirstRepeatedTitleRowLayout(current,table,pages).filter(cell=>cell.portable).length,(headerRows+delta)*columns);
    });
   }
  }finally{doc.free();}
 }
});

for(const format of ['hwp','hwpx'])test(format+' the first-title source requires at least two stored title rows',()=>{
 const doc=fixture(format);
 try{
  for(let index=columns;index<2*columns;index++)ok(doc.setCellProperties(...base,index,'{"isHeader":false}'));
  const state=snapshot(doc,format);
  assert.equal(state.structure!.tables[0].headerRows,1);
  assert.equal(readVerifiedFirstRepeatedTitleRow(doc,state),undefined);
 }finally{doc.free();}
});

for(const format of ['hwp','hwpx'])test(format+' inserts only the first body row after both unmerged title copies are verified',()=>{
 const operation={kind:'insert_table_row',target,index:headerRows,values:['검토','추가','완료']} as const;
 for(const rows of [15,17]){
  const doc=fixture(format,rows);
  try{
   const initial=snapshot(doc,format);
   const state={...initial,repeatedTitleFirstBodyInsertion:{target,index:headerRows}};
   const titles=assertTwoPageRepeatedTitleLayout(doc,initial.structure!.tables[0]);
   const run=()=>executeDocumentOperations(doc,state,[{...operation,values:[...operation.values]}]);
   if(rows===17){
    const before=bytes(doc,format);
    assert.throws(run,/반복 제목/);
    assert.deepEqual(bytes(doc,format),before);
   }else roundtrip(doc,format,run,owner=>{
    const table=assertHeading(owner,16,headerRows);
    assert.deepEqual(assertTwoPageRepeatedTitleLayout(owner,table),titles);
    assert.deepEqual(table.cells.filter(cell=>cell.row===headerRows).map(cell=>cell.text),operation.values);
   });
  }finally{doc.free();}
 }
});

for(const format of ['hwp','hwpx'] as const)test(`${format} deletes only the first body row of an unmerged two-page repeated header`,async()=>{
 const doc=fixture(format,15);
 try{
  ok(doc.applyCharFormatInCell(...base,0,0,0,doc.getCellParagraphLength(...base,0,0),'{"bold":true,"fontSize":1400}'));
  const state=snapshot(doc,format),starting=bytes(doc,format),[table]=state.structure!.tables;
  state.repeatedTitleBodyRowDeletionSources=readVerifiedRepeatedTitleBodyRowDeletion(doc,state);
  assert.deepEqual(state.repeatedTitleBodyRowDeletionSources,{[target]:{headerRows,indices:[headerRows]}});
  const titles=assertTwoPageRepeatedTitleLayout(doc,table);
  assert.equal(titles.length,6);
  const expected=table.cells.filter(cell=>cell.row!==headerRows).map((cell,index)=>({
   ...cell,index,row:cell.row>headerRows?cell.row-1:cell.row,
  }));
  const operation={kind:'delete_table_row',target,index:headerRows} as const;
  const ref={id:'r1',name:'row.txt',text:'첫 번째 표의 3행은 삭제할 본문 행입니다.'};
  const request='첨부 자료를 근거로 두 쪽에 걸친 반복 제목을 유지하고 첫 번째 표의 3행(본문)만 삭제해 주세요.';
  const generation={message:'첫 본문 행 삭제',operations:[operation],sourceIds:[ref.id]};
  const stages:string[]=[];
  let accept=false;
  const unchangedBody=doc.getTextRange(0,0,0,doc.getParagraphLength(0,0));
  const verify=(owner:any)=>{
   const after=assertHeading(owner,14,headerRows);
   assert.deepEqual(after.cells,expected);
   assert.deepEqual(assertTwoPageRepeatedTitleLayout(owner,after),titles);
   assert.equal(owner.getTextRange(0,0,0,owner.getParagraphLength(0,0)),unchangedBody);
  };
  const options={context:{request,document:state,references:[ref]},runId:'unmerged-first-body',
   signal:new AbortController().signal,isCurrent:()=>true,state:()=>{},
   editor:{snapshot:()=>state,preflight:async(base,proposal)=>{
    stages.push('preflight');
    const copy=new HwpDocument(starting);
    try{
     executeDocumentOperations(copy,base,proposal.operations);
     verify(copy);
     return {before:state.structure!,after:readStructure(copy)};
    }finally{copy.free();}
   },apply:async(_id,base,proposal)=>{
    stages.push('apply');
    executeDocumentOperations(doc,base,proposal.operations);
   }},
   reviewReferenceChanges:async review=>{
    stages.push('review');
    assert.deepEqual(review.operations,[operation]);
    assert.deepEqual(bytes(doc,format),starting);
    return accept;
   },
  } as RunOptions;
  await assert.rejects(()=>commitGeneration(options,generation),{name:'AbortError'});
  assert.deepEqual(stages,['preflight','review']);
  assert.deepEqual(bytes(doc,format),starting);
  const undo=doc.saveSnapshot();let redo:number|undefined;
  try{
   accept=true;stages.length=0;
   await commitGeneration(options,generation);
   assert.deepEqual(stages,['preflight','review','apply']);
   verify(doc);
   const artifact=format==='hwp'?doc.exportHwpWithReport():doc.exportHwpxWithReport();
   let savedBytes:Uint8Array;
   try{
    savedBytes=artifact.takeBytes();
    verifyPreservedExport(doc,savedBytes,format,artifact.contentLoss(),data=>new HwpDocument(data));
   }finally{artifact.free();}
   const saved=new HwpDocument(savedBytes);
   try{verify(saved);}finally{saved.free();}
   redo=doc.saveSnapshot();
   doc.restoreSnapshot(undo);assert.deepEqual(bytes(doc,format),starting);
   doc.restoreSnapshot(redo);assert.deepEqual(bytes(doc,format),savedBytes);
  }finally{if(redo!==undefined)doc.discardSnapshot(redo);doc.discardSnapshot(undo);}
 }finally{doc.free();}
});

for(const format of ['hwp','hwpx'])test(`${format} never offers a captioned, protected or single-page first body row in the new scope`,()=>{
 for(const scenario of ['caption','protected','single-page']){
  const before=fixture(format,scenario==='single-page'?5:15);
  let doc=before;
  try{
   if(scenario==='caption'){
    const zip=readOwnedZip(before.exportHwpx()),section=zip.find(([name]:[string,Buffer])=>name==='Contents/section0.xml')!;
    const caption='<hp:caption side="BOTTOM" fullSz="0" width="21000" gap="283" lastWidth="21000">'+
     '<hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="TOP" linkListIDRef="0" linkListNextIDRef="0" textWidth="0" textHeight="0" hasTextRef="0" hasNumRef="0">'+
     '<hp:p id="930" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0">'+
     '<hp:run charPrIDRef="0"><hp:t>검증용 표 캡션</hp:t></hp:run></hp:p></hp:subList></hp:caption>';
    const xml=section[1].toString('utf8');
    assert.match(xml,/<hp:inMargin/u);
    section[1]=Buffer.from(xml.replace('<hp:inMargin',caption+'<hp:inMargin'));
    const captioned=new HwpDocument(writeOwnedZip(zip));
    try{doc=new HwpDocument(bytes(captioned,format));}finally{captioned.free();}
    assert.notEqual(parsed(doc.getTableAxisCaptionEvidenceByPath(0,1,JSON.stringify([{controlIndex:0,cellIndex:0,cellParaIndex:0}]))),null);
    assert.equal(doc.pageCount(),2);
   }
   if(scenario==='protected')ok(doc.setCellProperties(...base,headerRows*columns,'{"cellProtect":true}'));
   const state=snapshot(doc,format),raw=bytes(doc,format);
   assert.equal(readVerifiedRepeatedTitleBodyRowDeletion(doc,state),undefined);
   if(scenario!=='single-page')assert.equal(readVerifiedFirstRepeatedTitleRow(doc,state),undefined);
   if(scenario==='caption'){
    const base={...state,repeatedTitleBodyRowDeletion:{target,index:headerRows}};
    assert.throws(()=>executeDocumentOperations(doc,base,[{kind:'delete_table_row',target,index:headerRows}]),/캡션이 없는 첫 본문 행/u);
   }
   assert.deepEqual(bytes(doc,format),raw);
  }finally{if(doc!==before)doc.free();before.free();}
 }
});

for(const format of ['hwp','hwpx'])test(format+' safely inserts and deletes throughout a simple continuous title span and its body boundary',()=>{
 const cases:Array<{op:EditOp;rows:number;titles:number;texts:string[]}>= [
  {op:{kind:'insert_table_row',target,index:0,values:['첫 새 제목','첫 새 제목2','첫 새 제목3']},rows:6,titles:3,texts:['첫 새 제목','제목0-0','제목1-0','본문2-0','본문3-0','본문4-0']},
  {op:{kind:'insert_table_row',target,index:1,values:['새 제목','새 제목2','새 제목3']},rows:6,titles:3,texts:['제목0-0','새 제목','제목1-0','본문2-0','본문3-0','본문4-0']},
  {op:{kind:'insert_table_row',target,index:2,values:['새 본문','새 본문2','새 본문3']},rows:6,titles:2,texts:['제목0-0','제목1-0','새 본문','본문2-0','본문3-0','본문4-0']},
  {op:{kind:'delete_table_row',target,index:0},rows:4,titles:1,texts:['제목1-0','본문2-0','본문3-0','본문4-0']},
  {op:{kind:'delete_table_row',target,index:1},rows:4,titles:1,texts:['제목0-0','본문2-0','본문3-0','본문4-0']},
  {op:{kind:'delete_table_row',target,index:2},rows:4,titles:2,texts:['제목0-0','제목1-0','본문3-0','본문4-0']},
 ];
 for(const entry of cases){
  const doc=fixture(format);
  try{const before=snapshot(doc,format),ops=validateEditOperations([entry.op],before);
   roundtrip(doc,format,()=>executeDocumentOperations(doc,before,ops),current=>{
    assertHeading(current,entry.rows,entry.titles);assert.deepEqual(rowTexts(current),entry.texts);
   });
  }finally{doc.free();}
 }
});

for(const format of ['hwp','hwpx'])test(format+' boundary edit rejects stale selection/revision evidence without a second mutation',()=>{
 const doc=fixture(format);
 try{
  const noRevision=snapshot(doc,format,'');const before=bytes(doc,format),op:EditOp={kind:'insert_table_row',target,index:2,values:['','','']};
  assert.throws(()=>executeDocumentOperations(doc,noRevision,[op]),/revision/);assert.deepEqual(bytes(doc,format),before);
  const stale=snapshot(doc,format);doc.insertTextInCell(...base,6,0,0,'외부 변경');const changed=bytes(doc,format);
  assert.throws(()=>executeDocumentOperations(doc,stale,[op]),/바뀌었습니다/);assert.deepEqual(bytes(doc,format),changed);
 }finally{doc.free();}
});

for(const format of ['hwp','hwpx'])for(const action of ['insert','delete'] as const)for(const failure of ['proof','save'] as const)test(
 format+' '+action+' title-span edit rolls back a '+failure+' failure',()=>{
 const doc=fixture(format);
 try{
  const state=snapshot(doc,format),before=bytes(doc,format),op:EditOp=action==='insert'?
   {kind:'insert_table_row',target,index:0,values:['','','']}:{kind:'delete_table_row',target,index:0};
  const injected=new Proxy(doc,{get(owner,property){
   const method=action==='insert'?'insertTableRow':'deleteTableRow';
   if(failure==='proof'&&property===method)return(...args:any[])=>{const result=owner[method](...args);
    owner.setCellProperties(...base,action==='insert'?3:0,JSON.stringify({isHeader:false}));return result;};
   if(failure==='save'&&property===(format==='hwp'?'exportHwpWithReport':'exportHwpxWithReport'))return()=>{throw Error('시험 저장 실패');};
   const value=Reflect.get(owner,property);return typeof value==='function'?value.bind(owner):value;
  }});
  assert.throws(()=>executeDocumentOperations(injected,state,validateEditOperations([op],state)),failure==='proof'?/반복 제목/:/시험 저장 실패/);
  assert.deepEqual(bytes(doc,format),before);assertHeading(doc,5,2);
 }finally{doc.free();}
});

for(const format of ['hwp','hwpx'])for(const rows of [5,18])test(format+` deletes one plain horizontal merge at the title/body boundary of a ${rows}-row table`,()=>{
 for(const row of [1,2]){
  const doc=fixture(format,rows);
  try{
   const secondary=row*columns+1;
   ok(doc.deleteTextInCell(...base,secondary,0,0,doc.getCellParagraphLength(...base,secondary,0)));
   ok(doc.mergeTableCells(...base,row,0,row,1));
   const state=snapshot(doc,format),table=state.structure!.tables[0];
   const owner=table.cells.find(cell=>cell.row===row&&cell.column===0)!;
   assert.equal(owner.columnSpan,2);
   assert.equal(owner.rowSpan,1);
   assert.equal(owner.editable,true);
   const frames=(current:any)=>Array.from({length:current.pageCount()},(_,page)=>parsed(current.getPageControlLayout(page)).controls
    .filter((control:any)=>control.type==='table'&&control.paraIdx===base[1]&&control.controlIdx===base[2])).flat();
   assert.equal(frames(doc).length>1,rows>5);
   const remaining=table.cells.filter(cell=>cell.row!==row).map((cell,index)=>({
    ...cell,index,row:cell.row>row?cell.row-1:cell.row,
   }));
   const op:EditOp={kind:'delete_table_row',target,index:row};
   const validated=validateEditOperations([op],state);
   roundtrip(doc,format,()=>executeDocumentOperations(doc,state,validated),current=>{
    const titles=row===1?1:2;
    const after=assertHeading(current,rows-1,titles);
    assert.deepEqual(after.cells,remaining);
    const fragments=frames(current);
    assert.equal(fragments.length>1,rows>5);
    const repeated=after.cells.filter(cell=>cell.row<titles).map(cell=>[cell.row,cell.column,cell.rowSpan,cell.columnSpan]);
    for(const fragment of fragments){
      assert.deepEqual(fragment.cells.slice(0,repeated.length).map((cell:any)=>[cell.row,cell.col,cell.rowSpan,cell.colSpan]),repeated);
      assert.ok(fragment.cells.slice(repeated.length).every((cell:any)=>cell.row>=titles));
    }
   });
  }finally{doc.free();}
 }
});

for(const format of ['hwp','hwpx'])for(const rows of [5,18])test(`${format} shrinks a plain vertical title merge in a ${rows}-row table`,()=>{
  const doc=fixture(format,rows);
  try{
    ok(doc.deleteTextInCell(...base,columns,0,0,doc.getCellParagraphLength(...base,columns,0)));
    ok(doc.mergeTableCells(...base,0,0,1,0));
    const state=snapshot(doc,format),table=state.structure!.tables[0],owner=table.cells[0];
    assert.equal(owner.rowSpan,2);
    assert.equal(owner.editable,true);
   assert.deepEqual(readVerifiedTitleMergeDeletion(doc,state),rows===5?{[target]:{index:1,headerRows:2,pages:1}}:undefined);
    const remaining=table.cells.filter(cell=>cell.row!==1).map((cell,index)=>index===0
      ?{...cell,index,rowSpan:1,properties:{...cell.properties,height:4200}}
      :{...cell,index,row:cell.row>1?cell.row-1:cell.row});
    const op:EditOp={kind:'delete_table_row',target,index:1};
    const validated=validateEditOperations([op],state);
    roundtrip(doc,format,()=>executeDocumentOperations(doc,state,validated),current=>{
      const table=assertHeading(current,rows-1,1);
      assert.deepEqual(table.cells,remaining);
      const fragments=Array.from({length:current.pageCount()},(_,page)=>parsed(current.getPageControlLayout(page)).controls
        .filter(control=>control.type==='table'&&control.paraIdx===base[1]&&control.controlIdx===base[2])).flat();
      assert.equal(fragments.length>1,rows>5);
      for(const fragment of fragments){
        const heading=fragment.cells.slice(0,columns);
        assert.deepEqual(heading.map(cell=>[cell.row,cell.col,cell.rowSpan,cell.colSpan]),[[0,0,1,1],[0,1,1,1],[0,2,1,1]]);
        assert.ok(fragment.cells.slice(columns).every(cell=>cell.row>0));
      }
    });
  }finally{doc.free();}
});

for(const format of ['hwp','hwpx'])test(`${format} two-page title shrink proves both repeated fragments around save`,()=>{
  const title='반복 제목';
  const doc=fixture(format,15);
  try{
   ok(doc.deleteTextInCell(...base,0,0,0,doc.getCellParagraphLength(...base,0,0)));
   ok(doc.insertTextInCell(...base,0,0,0,title));
   ok(doc.deleteTextInCell(...base,columns,0,0,doc.getCellParagraphLength(...base,columns,0)));
   ok(doc.mergeTableCells(...base,0,0,1,0));
   ok(doc.applyCharFormatInCell(...base,0,0,0,Array.from(title).length,'{"bold":true,"fontSize":1400}'));
   const state=snapshot(doc,format),before=bytes(doc,format);
   state.titleMergeDeletionSources=readVerifiedTitleMergeDeletion(doc,state);
   assert.deepEqual(state.titleMergeDeletionSources,{[target]:{index:1,headerRows:2,pages:2}});
   const [original]=state.structure!.tables;
   assert.equal(original.cells[0].properties.height,8700);
   assert.equal(assertTwoPageRepeatedTitleLayout(doc,original).length,5);
   const validated=validateEditOperations([{kind:'delete_table_row',target,index:1}],state);
   const edit=()=>executeDocumentOperations(doc,state,validated);
   const missingContinuation=new Proxy(doc,{get(owner,property){
    if(property==='getPageControlLayout')return(page:number)=>{
     const layout=parsed(owner.getPageControlLayout(page));
     if(page===1&&parsed(owner.getTableDimensions(...base)).rowCount===14)
      layout.controls=layout.controls.filter((control:any)=>control.type!=='table');
     return JSON.stringify(layout);
    };
    const value=Reflect.get(owner,property);return typeof value==='function'?value.bind(owner):value;
   }});
   assert.throws(()=>executeDocumentOperations(missingContinuation,state,validated),/반복 제목/u);
   assert.deepEqual(bytes(doc,format),before);
   const style=doc.getCellCharPropertiesAt(...base,0,0,0);
   roundtrip(doc,format,edit,current=>{
    const saved=assertHeading(current,14,1),owner=saved.cells[0];
    assert.equal(owner.rowSpan,1);assert.equal(owner.properties.height,4200);
    assert.equal(owner.text,title);assert.equal(current.getCellCharPropertiesAt(...base,0,0,0),style);
    assert.equal(saved.cells.find(cell=>cell.row===13&&cell.column===2)?.text,'본문14-2');
    assert.equal(assertTwoPageRepeatedTitleLayout(current,saved).length,3);
   });
  }finally{doc.free();}
});

for(const format of ['hwp','hwpx'])test(`${format} an explicit two-page title request rejects collapse before review`,async()=>{
 const doc=fixture(format,13,true);
 try{
  ok(doc.deleteTextInCell(...base,columns,0,0,doc.getCellParagraphLength(...base,columns,0)));
  ok(doc.mergeTableCells(...base,0,0,1,0));
  const state=snapshot(doc,format),before=bytes(doc,format);
  state.titleMergeDeletionSources=readVerifiedTitleMergeDeletion(doc,state);
  assert.deepEqual(state.titleMergeDeletionSources,{[target]:{index:1,headerRows:2,pages:2}});
  state.repeatedTitleBodyRowDeletionSources=readVerifiedRepeatedTitleBodyRowDeletion(doc,state,state.titleMergeDeletionSources);
  assert.ok(state.repeatedTitleBodyRowDeletionSources?.[target].indices.includes(12));
  const reference={id:'r1',name:'edit.txt',text:'첫 번째 표의 13행은 삭제할 본문 행입니다.'};
  const operations=validateEditOperations([{kind:'delete_table_row',target,index:12}],state);
  const generation={message:'행 삭제 제안',sourceIds:[reference.id],operations};
  const visits:string[]=[];
  const options={context:{request:'첨부 자료를 근거로 두 쪽에 걸친 반복 제목을 유지하고 첫 번째 표의 13행(본문)만 삭제해 주세요.',
   document:state,references:[reference]},runId:'repeat-title',signal:new AbortController().signal,isCurrent:()=>true,state:()=>{},
   editor:{snapshot:()=>state,preflight:async(base,proposal)=>{
    visits.push('preflight');
    const copy=new HwpDocument(bytes(doc,format));
    try{executeDocumentOperations(copy,base,proposal.operations);return {before:state.structure!,after:readStructure(copy)};}
    finally{copy.free();}
   },apply:async(_id,base,proposal)=>{visits.push('apply');executeDocumentOperations(doc,base,proposal.operations);}},
   reviewReferenceChanges:async()=>{visits.push('review');return true;},
  } as RunOptions;
  await assert.rejects(()=>commitGeneration(options,generation),/반복 제목이 두 쪽/u);
  assert.deepEqual(visits,['preflight']);
  assert.equal(doc.pageCount(),2);assert.deepEqual(bytes(doc,format),before);

  visits.length=0;
  options.context.request='첨부 자료를 근거로 첫 번째 표의 13행(본문)만 삭제해 주세요.';
  await commitGeneration(options,generation);
  assert.deepEqual(visits,['preflight','review','apply']);
  const saved=new HwpDocument(bytes(doc,format));
  try{
   assert.equal(doc.pageCount(),1);assert.equal(saved.pageCount(),1);
   assertHeading(doc,12,2);assertHeading(saved,12,2);
  }finally{saved.free();}
 }finally{doc.free();}
});

for(const format of ['hwp','hwpx'])test(format+' boundary deletion fails closed for crossing spans, fields and complex owner cells',()=>{
 for(const mode of ['crossing','vertical-owner','field','complex','object'] as const){
  const doc=fixture(format);
  try{
   if(mode==='crossing')ok(doc.mergeTableCells(...base,1,0,2,0));
   if(mode==='vertical-owner')ok(doc.mergeTableCells(...base,0,0,1,0));
   if(mode==='field'){ok(doc.insertClickHereFieldInCell(...base,3,0,0,false,'안내','설명','제목 필드',true));doc.setFieldValueByName('제목 필드','값');}
   if(mode==='complex'){ok(doc.splitParagraphInCell(...base,3,0,2));doc.insertTextInCell(...base,3,1,0,'둘째 문단');}
   const state=snapshot(doc,format),before=bytes(doc,format),table=state.structure!.tables[0];
   if(mode==='object')table.cells.find(cell=>cell.row===1&&cell.column===0)!.axisPicture={signature:'a'.repeat(64),left:0,top:0};
   assert.equal(readVerifiedTitleMergeDeletion(doc,state),undefined);
   const op:EditOp={kind:'delete_table_row',target,index:1};
   assert.throws(()=>validateEditOperations([op],state),/반복 제목|병합|그림|필드|개체|보존 상태/);
   assert.deepEqual(bytes(doc,format),before,mode);
  }finally{doc.free();}
 }
});

test('first body row complex owner deletion is refused by the same boundary policy',()=>{
 const doc=fixture('hwpx');
 try{
  ok(doc.splitParagraphInCell(...base,6,0,2));doc.insertTextInCell(...base,6,1,0,'둘째 문단');
  const state=snapshot(doc,'hwpx'),before=bytes(doc,'hwpx'),op:EditOp={kind:'delete_table_row',target,index:2};
  assert.throws(()=>validateEditOperations([op],state),/개체|보존 상태/);assert.deepEqual(bytes(doc,'hwpx'),before);
 }finally{doc.free();}
});

for(const format of ['hwp','hwpx'])for(const position of ['first-body','first-body-on-second-page'])test(
 `${format} approves a single horizontal merge in the ${position} row without changing the two repeated titles`,async()=>{
 const doc=fixture(format,15);
 const mergedCopy=(at:number,column:number,throughRow:number,throughColumn:number)=>{
  const companion=readStructure(doc).tables[0].cells.find(c=>c.row===throughRow&&c.column===throughColumn)!;
  ok(doc.deleteTextInCell(...base,companion.index,0,0,doc.getCellParagraphLength(...base,companion.index,0)));
  ok(doc.mergeTableCells(...base,at,column,throughRow,throughColumn));
 };
 const secondPageBody=(owner:any)=>{
  const frame=parsed(owner.getPageControlLayout(1)).controls.find((c:any)=>c.type==='table'&&c.secIdx===base[0]&&
    c.paraIdx===base[1]&&c.controlIdx===base[2]);
  return frame?.cells.find((c:any)=>c.row>=headerRows)?.row;
 };
 try{
  mergedCopy(0,0,1,0);
  ok(doc.applyCharFormatInCell(...base,0,0,0,doc.getCellParagraphLength(...base,0,0),'{"bold":true,"fontSize":1400}'));
  const index=position==='first-body'?headerRows:secondPageBody(doc);
  if(position==='first-body-on-second-page')assert.ok(Number.isSafeInteger(index)&&index>headerRows);
  mergedCopy(index,0,index,1);
  if(position==='first-body-on-second-page')assert.equal(secondPageBody(doc),index);
  const state=snapshot(doc,format),[original]=state.structure!.tables,sourceBytes=bytes(doc,format);
  const undo=doc.saveSnapshot();let redo:number|undefined;
  const approvalStages:string[]=[];
  let approved=false;
  const operation={kind:'delete_table_row',target,index} as const;
  const reference={id:'r1',name:'row.txt',text:`첫 번째 표의 ${index+1}행은 삭제할 본문 행입니다.`};
  const request=`첨부 자료를 근거로 두 쪽에 걸친 반복 제목을 유지하고 첫 번째 표의 ${index+1}행(본문)만 삭제해 주세요.`;
  const proposal={message:'본문 행 삭제',operations:[operation],sourceIds:[reference.id]};
  const sourceTitles=assertTwoPageRepeatedTitleLayout(doc,original);
  try{
   assert.equal(readVerifiedTitleMergeDeletion(doc,state),undefined);
   state.repeatedTitleBodyRowDeletionSources=readVerifiedRepeatedTitleBodyRowDeletion(doc,state);
   assert.deepEqual(state.repeatedTitleBodyRowDeletionSources,{[target]:{headerRows,indices:[index]}});
   const expected=original.cells.filter(cell=>cell.row!==index).map((cell,next)=>({
    ...cell,index:next,row:cell.row>index?cell.row-1:cell.row,
   }));
   const expectedBody=doc.getTextRange(0,0,0,doc.getParagraphLength(0,0));
   const verify=(current:any)=>{
    const table=assertHeading(current,14,2);
    assert.deepEqual(table.cells,expected);
    assert.deepEqual(assertTwoPageRepeatedTitleLayout(current,table),sourceTitles);
    assert.equal(current.getTextRange(0,0,0,current.getParagraphLength(0,0)),expectedBody);
   };
   const options={context:{request,document:state,references:[reference]},runId:'repeated-body-horizontal',
    signal:new AbortController().signal,isCurrent:()=>true,state:()=>{},
    editor:{snapshot:()=>state,preflight:async(base,result)=>{
     approvalStages.push('preflight');
     assert.deepEqual(base.repeatedTitleBodyRowDeletion,{target,index});
     const copy=new HwpDocument(sourceBytes);
     try{executeDocumentOperations(copy,base,result.operations);verify(copy);return {before:state.structure!,after:readStructure(copy)};}
     finally{copy.free();}
    },apply:async(_id,base,result)=>{
     approvalStages.push('apply');
     executeDocumentOperations(doc,base,result.operations);
    }},
    reviewReferenceChanges:async(review)=>{
     approvalStages.push('review');
     assert.deepEqual(review.operations,[operation]);
     return approved;
    },
   } as RunOptions;
   await assert.rejects(()=>commitGeneration(options,proposal),{name:'AbortError'});
   assert.deepEqual(approvalStages,['preflight','review']);
   assert.deepEqual(bytes(doc,format),sourceBytes);
   approved=true;approvalStages.length=0;
   await commitGeneration(options,proposal);
   assert.deepEqual(approvalStages,['preflight','review','apply']);
   verify(doc);
   const result=bytes(doc,format),saved=new HwpDocument(result);
   redo=doc.saveSnapshot();
   try{verify(saved);}finally{saved.free();}
   doc.restoreSnapshot(undo);assert.deepEqual(bytes(doc,format),sourceBytes);
   doc.restoreSnapshot(redo);assert.deepEqual(bytes(doc,format),result);
  }finally{if(redo!==undefined)doc.discardSnapshot(redo);doc.discardSnapshot(undo);}
 }finally{doc.free();}
});

for(const format of ['hwp','hwpx'])for(const mode of ['protected','title-crossing'])test(
 `${format} rejects a horizontal-body deletion with a ${mode} cell before preflight`,async()=>{
 const doc=fixture(format,15);
 try{
  const row=mode==='title-crossing'?1:0,bodyIndex=12;
  ok(doc.deleteTextInCell(...base,(row+1)*columns,0,0,doc.getCellParagraphLength(...base,(row+1)*columns,0)));
  ok(doc.mergeTableCells(...base,row,0,row+1,0));
  const second=(at:number,col:number)=>readStructure(doc).tables[0].cells.find(c=>c.row===at&&c.column===col)!.index;
  const companion=second(bodyIndex,1);
  ok(doc.deleteTextInCell(...base,companion,0,0,doc.getCellParagraphLength(...base,companion,0)));
  ok(doc.mergeTableCells(...base,bodyIndex,0,bodyIndex,1));
  if(mode==='protected')ok(doc.setCellProperties(...base,second(bodyIndex,0),'{"cellProtect":true}'));
  const state=snapshot(doc,format),before=bytes(doc,format);
  assert.equal(readVerifiedTitleMergeDeletion(doc,state),undefined);
  assert.equal(readVerifiedRepeatedTitleBodyRowDeletion(doc,state),undefined);
  const ref={id:'r1',name:'row.txt',text:'첫 번째 표의 13행은 삭제할 본문 행입니다.'};
  const options={context:{request:'첨부 자료를 근거로 두 쪽에 걸친 반복 제목을 유지하고 첫 번째 표의 13행(본문)만 삭제해 주세요.',
   document:state,references:[ref]},runId:'repeated-body-negative',signal:new AbortController().signal,isCurrent:()=>true,state:()=>{},
   editor:{snapshot:()=>state,preflight:async()=>assert.fail('preflight ran'),apply:async()=>assert.fail('apply ran')},
   reviewReferenceChanges:async()=>assert.fail('review ran')} as unknown as RunOptions;
  await assert.rejects(()=>commitGeneration(options,{message:'본문 행 삭제',operations:[{kind:'delete_table_row',target,index:bodyIndex}],
   sourceIds:[ref.id]}),/두 쪽 반복 제목을 유지할 표와 본문 행 하나/u);
  assert.deepEqual(bytes(doc,format),before);
 }finally{doc.free();}
});

for(const format of ['hwp','hwpx'])test(format+' inserts immediately before the final repeated title and keeps the original page count',()=>{
 for(const [rows,horizontal] of [[5,false],[15,false],[5,true],[15,true],[17,false]] as const){
  const doc=fixture(format,rows),index=headerRows-1;
  try{
   if(horizontal){
    const cell=index*columns+1;
    ok(doc.deleteTextInCell(...base,cell,0,0,doc.getCellParagraphLength(...base,cell,0)));
    ok(doc.mergeTableCells(...base,index,0,index,1));
   }
   const initial=snapshot(doc,format),pages=doc.pageCount();
   const evidence=readVerifiedLastRepeatedTitleRowInsertion(doc,initial);
   assert.deepEqual(evidence,{[target]:{index,headerRows,pages}});
   const marked={...initial,lastRepeatedTitleRowInsertion:{target,index,pages:pages as 1|2}};
   const values=['검토','승인','완료'];
   const edit=()=>executeDocumentOperations(doc,marked,[{kind:'insert_table_row',target,index,values}]);
   if(rows===17){
    const original=bytes(doc,format);
    assert.throws(edit,{message:'반복 제목 행 편집 후 원래 쪽 수를 유지하지 못했습니다.'});
    assert.deepEqual(bytes(doc,format),original);
    continue;
   }
   roundtrip(doc,format,edit,current=>{
    const edited=assertHeading(current,rows+1,headerRows+1);
    assert.equal(current.pageCount(),pages);
    assert.deepEqual(edited.cells.filter(cell=>cell.row===index).map(cell=>cell.text),values);
    assert.equal(edited.cells.find(cell=>cell.row===index+1&&cell.column===0)?.columnSpan,horizontal?2:1);
    assert.deepEqual(edited.cells.filter(cell=>cell.row!==index).map(({index:_,row,...cell})=>
     ({...cell,row:row-(row>index?1:0)})),initial.structure!.tables[0].cells.map(({index:_,...cell})=>cell));
   });
  }finally{doc.free();}
 }
});

for(const format of ['hwp','hwpx'])test(format+' keeps one earlier vertical title merge and declines a merge across the insertion seam',()=>{
 const index=2,values=['검토','승인','완료'];
 for(const rows of [6,15])for(const crossing of [false,true]){
  const doc=fixture(format,rows);
  try{
   for(let col=0;col<columns;col++)
    ok(doc.setCellProperties(...base,index*columns+col,'{"isHeader":true}'));
   const row=crossing?1:0,secondary=(row+1)*columns;
   ok(doc.deleteTextInCell(...base,secondary,0,0,doc.getCellParagraphLength(...base,secondary,0)));
   ok(doc.mergeTableCells(...base,row,0,row+1,0));
   const merged=row*columns;
   ok(doc.applyCharFormatInCell(...base,merged,0,0,doc.getCellParagraphLength(...base,merged,0),'{"bold":true,"fontSize":1400}'));
   const state=snapshot(doc,format),[table]=state.structure!.tables;
   const pages=doc.pageCount() as 1|2;
   assert.equal(pages,rows===6?1:2);
   const owner=table.cells.find(cell=>cell.row===row&&cell.column===0)!;
   assert.deepEqual([owner.rowSpan,owner.columnSpan],[2,1]);
   const evidence=readVerifiedLastRepeatedTitleRowInsertion(doc,state);
   const marked={...state,lastRepeatedTitleRowInsertion:{target,index,pages}};
   const edit=()=>executeDocumentOperations(doc,marked,[{kind:'insert_table_row',target,index,values}]);
   if(crossing){
    assert.equal(evidence,undefined);
    const original=bytes(doc,format);
    assert.throws(edit,/병합/u);
    assert.deepEqual(bytes(doc,format),original);
    continue;
   }
   assert.deepEqual(evidence,{[target]:{index,headerRows:3,pages}});
   assert.equal(readVerifiedFirstRepeatedTitleRow(doc,state),undefined);
   const initialLayout=assertLastRepeatedTitleInsertionLayout(doc,table,pages)[owner.index];
   const style=doc.getCellCharPropertiesAt(...base,owner.index,0,0);
   assert.equal(parsed(style).bold,true);
   roundtrip(doc,format,edit,current=>{
    const edited=assertHeading(current,rows+1,4),sameOwner=edited.cells.find(cell=>cell.row===row&&cell.column===0)!;
    assert.deepEqual(sameOwner,owner);
    assert.equal(current.getCellCharPropertiesAt(...base,sameOwner.index,0,0),style);
    assert.equal(current.pageCount(),pages);
    assert.deepEqual(assertLastRepeatedTitleInsertionLayout(current,edited,pages)[sameOwner.index],initialLayout);
    assert.deepEqual(edited.cells.filter(cell=>cell.row===index).map(cell=>cell.text),values);
   });
  }finally{doc.free();}
 }
});

for(const format of ['hwp','hwpx'])test(format+' retains multiple noncrossing merges in the repeated title grid',()=>{
 const index=2,values=['검토','승인','완료'];
 for(const rows of [6,15]){
  const doc=fixture(format,rows);
  try{
   for(let col=0;col<columns;col++)
    ok(doc.setCellProperties(...base,index*columns+col,'{"isHeader":true}'));
   for(const [firstRow,lastRow,lastColumn] of [[0,1,1],[2,2,2]]){
    const table=readStructure(doc).tables[0];
    for(const cell of table.cells.filter(c=>c.row>=firstRow&&c.row<=lastRow&&c.column<=lastColumn&&(c.row!==firstRow||c.column!==0)))
     ok(doc.deleteTextInCell(...base,cell.index,0,0,doc.getCellParagraphLength(...base,cell.index,0)));
    ok(doc.mergeTableCells(...base,firstRow,0,lastRow,lastColumn));
   }
   const state=snapshot(doc,format),[table]=state.structure!.tables,pages=doc.pageCount() as 1|2;
   const layout=assertLastRepeatedTitleInsertionLayout(doc,table,pages),initial=bytes(doc,format);
   assert.deepEqual(readVerifiedLastRepeatedTitleRowInsertion(doc,state),{[target]:{index,headerRows:3,pages}});
   assert.deepEqual(bytes(doc,format),initial);
   const marked={...state,lastRepeatedTitleRowInsertion:{target,index,pages}};
   roundtrip(doc,format,()=>executeDocumentOperations(doc,marked,[{kind:'insert_table_row',target,index,values}]),current=>{
    const edited=assertHeading(current,rows+1,4);
    assert.equal(current.pageCount(),pages);
    assert.deepEqual(edited.cells.filter(cell=>cell.row===index).map(cell=>cell.text),values);
    assert.deepEqual(edited.cells.filter(cell=>cell.rowSpan>1||cell.columnSpan>1).map(c=>[c.row,c.column,c.rowSpan,c.columnSpan]),
     [[0,0,2,2],[3,0,1,3]]);
    assert.deepEqual(assertLastRepeatedTitleInsertionLayout(current,edited,pages)[0],layout[0]);
    assert.deepEqual(edited.cells.filter(cell=>cell.row!==index).map(({index:_,row,...cell})=>
     ({...cell,row:row-(row>index?1:0)})),table.cells.map(({index:_,...cell})=>cell));
   });
  }finally{doc.free();}
 }
});
