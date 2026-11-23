import assert from 'node:assert/strict';
import test from 'node:test';
import {changedTextExcerpts,describeAgentChanges,describeStructureChanges} from '../src/ui/agent-changes.ts';
import {readFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {executeDocumentOperations} from '../src/adapters/rhwp/execute.ts';
import {verifyPreservedExport} from '../src/adapters/rhwp/preservation.ts';
import {readStructure} from '../src/adapters/rhwp/structure.ts';
import {validateEditOperations} from '../src/modules/document/public/index.ts';
import {describeReferenceOperation} from '../src/ui/reference-change-details.ts';
import {runOnce,type RunOptions} from '../src/modules/agent/application/run-once.ts';
import type {AgentMasterPage,NestedTable,Receipt,Snapshot,Structure,Table} from '../src/modules/document/public/types.ts';

const table=(paragraph:number,text:string):Table=>({id:`s0p${paragraph}t0`,section:0,paragraph,control:0,rows:1,columns:1,editable:true,
 cells:[{index:0,row:0,column:0,rowSpan:1,columnSpan:1,text,editable:true,properties:{width:1000,height:1000}}]});
const structure=(tables:Table[]):Structure=>({sections:[],paragraphs:[],tables,unsupportedControls:[]});
const receipt=(before:Table[],after:Table[]):Receipt=>({runId:'run',beforeRevision:'a',afterRevision:'b',before:'표',after:'표',
 operationCount:1,beforeStructure:structure(before),afterStructure:structure(after)});

test('the exact table review shows only changed pagination and title row values',()=>{
 const original:Table={...table(0,'대상'),headerRows:0,pagination:{mode:'none',repeatHeader:false}};
 const sibling:Table={...table(1,'이웃'),headerRows:1,pagination:{mode:'cell',repeatHeader:true}};
 const changed=(update:Partial<Table>)=>describeAgentChanges(receipt([original,sibling],[{...original,...update},sibling]));
 assert.deepEqual(changed({pagination:{mode:'row',repeatHeader:false}}),[
  '1구역 1문단 표 (1번) (1행 × 1열) · 쪽 나눔 나누지 않음 → 행 단위 변경',
 ]);
 assert.deepEqual(changed({headerRows:1,pagination:{mode:'cell',repeatHeader:true}}),[
  '1구역 1문단 표 (1번) (1행 × 1열) · 제목 행 0행 → 1행, 쪽 나눔 나누지 않음 → 셀 단위, 쪽마다 제목 반복 꺼짐 → 켜짐 변경',
 ]);
 assert.deepEqual(changed({headerRows:null}),['1구역 1문단 표 (1번) (1행 × 1열) · 제목 행 변경']);
 assert.deepEqual(changed({}),[]);
});

test('long paragraph and cell comparisons show the changed value after a shared Unicode prefix', () => {
 const prefix='자료😀'.repeat(300),original=prefix+'예산 12만원',revised=prefix+'예산 18만원';
 const [left,right]=changedTextExcerpts(original,revised,700);
 assert.ok(left.startsWith('…') && left.endsWith('12만원'));assert.ok(right.endsWith('18만원'));
 assert.ok(left.isWellFormed() && right.isWellFormed());
 assert.ok(describeAgentChanges(receipt([table(0,original)],[table(0,revised)])).some(line=>line.includes('12만원')&&line.includes('18만원')));
});

test('column review gives saved before and after values for the changed section only',()=>{
 const base=receipt([],[]);
 const columns={columnCount:2,columnType:1,sameWidth:false,spacing:3600};
 const unchanged={index:0,page:{},columns};
 base.beforeStructure!.sections=[unchanged,{...unchanged,index:1}];
 base.afterStructure!.sections=[unchanged,{index:1,page:{},columns:{columnCount:3,columnType:0,sameWidth:true,spacing:3601}}];
 assert.deepEqual(describeStructureChanges(base),[
  '2구역 · 다단 · 단 수 2단 → 3단, 단 종류 배분 → 일반, 단 너비 다름 → 같음, 저장된 단 간격 12.7 mm → 12.704 mm',
 ]);
 base.afterStructure!.sections=[unchanged,{...unchanged,index:1}];
 assert.deepEqual(describeStructureChanges(base),[]);
 base.afterStructure!.sections=[unchanged,{...unchanged,index:1,columns:{...columns,columnType:99}}];
 assert.deepEqual(describeStructureChanges(base),['2구역 · 다단 변경']);
});

test('HWP and HWPX approval compares stored tabs and HWPX line numbers after a verified round trip',{
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!);
 const {default:init,HwpDocument}=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await init({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const source=HwpDocument.createEmpty(),text='합성 본문\t탭과 줄 번호';
 try{
  source.createBlankDocument();
  source.insertText(0,0,0,text);
  assert.equal(JSON.parse(source.setSectionDef(0,JSON.stringify({defaultTabSpacing:8000}))).ok,true);
  for(const format of ['hwp','hwpx'] as const){
   const bytes=format==='hwp'?source.exportHwp():source.exportHwpx();
   const original=new HwpDocument(bytes),working=new HwpDocument(bytes);
   try{
    if(format==='hwpx')for(const doc of [original,working]){
     const settings={enabled:true,restartType:1,countBy:1,startNumber:4,distance:1417};
     assert.equal(JSON.parse(doc.setLineNumberSettings(0,JSON.stringify(settings))).ok,true);
    }
    const before=readStructure(original);
    const base:Snapshot={name:`synthetic.${format}`,revision:'revision',limitations:[],structure:before,
     nodes:[{id:'s0p0',section:0,paragraph:0,text,editable:true}]};
    const tabs={kind:'set_section_tabs' as const,section:0,spacingPt:27.003};
    const numbering={kind:'set_line_numbers' as const,section:0,enabled:true,restart:'section' as const,countBy:3,startNumber:9,distanceMm:6.00001};
    const operations=validateEditOperations(format==='hwp'?[tabs]:[tabs,numbering],base);
    executeDocumentOperations(working,base,operations);
    const artifact=format==='hwp'?working.exportHwpWithReport():working.exportHwpxWithReport();
    try{
     const saved=artifact.takeBytes();
     verifyPreservedExport(working,saved,format,artifact.contentLoss(),bytes=>new HwpDocument(bytes));
     const reopened=new HwpDocument(saved);
     try{
      const after=readStructure(reopened);
      assert.equal(before.sections[0].defaultTabSpacingPt,40);
      assert.equal(after.sections[0].defaultTabSpacingPt,27.005);
      const expected=['1구역 · 기본 탭 40 → 27.005 pt'];
      if(format==='hwpx'){
       assert.equal(after.sections[0].lineNumbers?.startNumber,9);
       expected.push('1구역 · 줄 번호 · 매기기 쪽마다 새 번호 → 구역마다 새 번호, 표시 간격 1줄 → 3줄, 시작 번호 4 → 9, 본문과의 간격 4.999 mm → 6.001 mm');
      }
      assert.deepEqual(describeStructureChanges({beforeStructure:before,afterStructure:after}),expected);
      const review={request:'검수',document:{name:base.name,nodes:base.nodes},tableLocations:[],shapeFills:{},referenceNames:[],operations,verifiedStructure:{before,after}};
      assert.deepEqual(describeReferenceOperation(tabs,review),{heading:'1구역 · 기본 탭'});
      if(format==='hwpx')assert.deepEqual(describeReferenceOperation(numbering,review),{heading:'1구역 · 줄 번호'});
      assert.equal(describeReferenceOperation(tabs,{...review,verifiedStructure:undefined}).description,'27.003 pt');
      assert.deepEqual(readStructure(original),before);
      assert.equal(reopened.getTextRange(0,0,0,reopened.getParagraphLength(0,0)),text);
     }finally{reopened.free();}
    }finally{artifact.free();}
   }finally{original.free();working.free();}
  }
 }finally{source.free();}
});

test('approval shows numbering enabled or disabled without treating inactive values as previous displayed settings',()=>{
 const source=receipt([],[]),settings={enabled:true,restart:'page' as const,countBy:2,startNumber:3,distanceMm:5,editable:true};
 source.beforeStructure!.sections=[{index:0,page:{},lineNumbers:{...settings,enabled:false,countBy:1,editable:false}}];
 source.afterStructure!.sections=[{index:0,page:{},lineNumbers:settings}];
 assert.deepEqual(describeStructureChanges(source),['1구역 · 줄 번호 · 꺼짐 → 켜짐, 매기기 쪽마다 새 번호, 표시 간격 2줄, 시작 번호 3, 본문과의 간격 5 mm']);
 assert.deepEqual(describeStructureChanges({beforeStructure:source.afterStructure,afterStructure:source.beforeStructure}),['1구역 · 줄 번호 · 켜짐 → 꺼짐']);
});

test('HWP and HWPX review discloses parallel to normal columns when the requested count and gap stay the same',{
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!);
 const {default:init,HwpDocument}=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await init({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const source=HwpDocument.createEmpty(),text='합성 두 단 자료';
 try{
  source.createBlankDocument();
  source.insertText(0,0,0,text);
  assert.equal(JSON.parse(source.setColumnDef(0,2,2,1,3600)).ok,true);
  for(const format of ['hwp','hwpx'] as const){
   const bytes=format==='hwp'?source.exportHwp():source.exportHwpx();
   const original=new HwpDocument(bytes),working=new HwpDocument(bytes);
   try{
    const before=readStructure(original);
    const base:Snapshot={name:`synthetic.${format}`,revision:'revision',limitations:[],structure:before,
     nodes:[{id:'s0p0',section:0,paragraph:0,text,editable:true}]};
    const operations=validateEditOperations([{kind:'set_columns',section:0,count:2,spacingMm:12.7}],base);
    executeDocumentOperations(working,base,operations);
    const artifact=format==='hwp'?working.exportHwpWithReport():working.exportHwpxWithReport();
    try{
     const saved=artifact.takeBytes();
     verifyPreservedExport(working,saved,format,artifact.contentLoss(),bytes=>new HwpDocument(bytes));
     const reopened=new HwpDocument(saved);
     try{
      const after=readStructure(reopened);
      assert.deepEqual(before.sections[0].columns,{columnCount:2,columnType:2,sameWidth:true,spacing:3600});
      assert.deepEqual(after.sections[0].columns,{...before.sections[0].columns,columnType:0});
      assert.deepEqual(describeStructureChanges({beforeStructure:before,afterStructure:after}),['1구역 · 다단 · 단 종류 평행 → 일반']);
      assert.deepEqual(readStructure(original),before);
      assert.equal(reopened.getTextRange(0,0,0,reopened.getParagraphLength(0,0)),text);
     }finally{reopened.free();}
    }finally{artifact.free();}
   }finally{original.free();working.free();}
  }
 }finally{source.free();}
});

test('review shows cell-local image positions while hiding private signatures and native ID churn', () => {
 const old=table(0,''),next=table(0,'');
 old.cells[0].axisPicture={signature:'internal-hash-from',left:3,top:4};
 next.cells[0].axisPicture={signature:'internal-hash-to',left:3,top:4};
 assert.deepEqual(describeAgentChanges(receipt([old],[next])),[]);
 next.cells[0].axisPicture.top=9;
 const lines=describeAgentChanges(receipt([old],[next]));
 assert.ok(lines.some(line=>line.includes('1행 1열')&&line.includes('(3, 4) → (3, 9) px')));
 assert.ok(lines.every(line=>!line.includes('internal-hash')));
});

test('caption comparison shows the changed Unicode text and published line count at its nested owner',()=>{
 const nested={...table(2,''),id:'s0p2t0c1p0t0',ancestors:[{controlIndex:0,cellIndex:1,cellParaIndex:0}]} as NestedTable;
 const beforeStructure={...structure([]),nestedTables:[nested]};
 const prefix='보존 😀 '.repeat(100);
 const before={target:nested.id,paragraph:1,direction:'Right' as const,page:2,lineCount:1,text:prefix+'확정 전'};
 const after={...before,lineCount:2,text:prefix+'확정 후'};
 const [line,...extra]=describeStructureChanges({beforeStructure,afterStructure:beforeStructure,
  nestedCaptionPreview:{before,after}});
 assert.match(line,/1구역 3문단.*중첩 표.*3쪽 표 오른쪽 캡션 2번째 문단/u);
 assert.match(line,/확정 전” → “.*확정 후”.*1줄 → 2줄/u);
 assert.ok(line.isWellFormed());
 assert.doesNotMatch(line,/s0p2t0c1p0t0|\bcellParaIndex\b/u);
 assert.deepEqual(extra,[]);
 assert.deepEqual(describeStructureChanges({beforeStructure,afterStructure:beforeStructure,
  nestedCaptionPreview:{before,after:before}}),[]);
});

test('the saved header text is compared at its exact section and page scope in HWP and HWPX',{
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!);
 const {default:init,HwpDocument}=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await init({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const source=HwpDocument.createEmpty();
 try{
  source.createBlankDocument();source.insertText(0,0,0,'본문');
  source.createHeaderFooter(0,true,0);source.insertTextInHeaderFooter(0,true,0,0,0,'접수 😀 전');
  source.createHeaderFooter(0,false,2);source.insertTextInHeaderFooter(0,false,2,0,0,'별도 꼬리말');
  for(const format of ['hwp','hwpx']){
   const save=(doc:any)=>format==='hwp'?doc.exportHwp():doc.exportHwpx();
   const original=new HwpDocument(save(source));
   try{
    const before=readStructure(original);
    original.deleteTextInHeaderFooter(0,true,0,0,5,1);original.insertTextInHeaderFooter(0,true,0,0,5,'후');
    const reopened=new HwpDocument(save(original));
    try{
     const after=readStructure(reopened);
     const lines=describeStructureChanges({beforeStructure:before,afterStructure:after});
     assert.ok(lines.includes('1구역 · 머리말 (양쪽 기본) · 문구 “접수 😀 전” → “접수 😀 후”'),format+' '+lines.join('\n'));
     assert.ok(lines.every(line=>!/별도 꼬리말|머리말·꼬리말 변경/u.test(line)));
     assert.deepEqual(after.sections[0].headerFooters?.filter(item=>item.story==='footer'),
       before.sections[0].headerFooters?.filter(item=>item.story==='footer'));
    }finally{reopened.free();}
   }finally{original.free();}
  }
 }finally{source.free();}
});

test('HWP and HWPX review compares formulas after reopening even when the calculated value stays identical', {
 skip: !process.env.JUEONY_ENGINE_PACKAGE && 'requires the patched formula engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!);
 const {default:init,HwpDocument}=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await init({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const source=HwpDocument.createEmpty();
 try{
  source.createBlankDocument();source.splitParagraph(0,0,0);source.createTable(0,1,0,1,2);
  source.setCellProperties(0,1,0,0,JSON.stringify({width:7200}));
  assert.equal(JSON.parse(source.insertTableFormulaField(0,1,0,1,'','=2+3','%g')).value,'5');
  for(const format of ['hwp','hwpx']){
   const save=(d:any)=>format==='hwp'?d.exportHwp():d.exportHwpx();
   const old=new HwpDocument(save(source));
   try{
    const before=readStructure(old);
    old.setCellProperties(0,1,0,0,JSON.stringify({width:14400}));
    const field=JSON.parse(old.getFieldList()).find((item:any)=>item.fieldType==='formula');
    assert.equal(JSON.parse(old.updateTableFormulaField(0,1,0,1,field.fieldId,field.command,'=1+4','%g')).value,'5');
    const reopened=new HwpDocument(save(old));
    try{
     const after=readStructure(reopened);
     const lines=describeAgentChanges({...receipt([],[]),beforeStructure:before,afterStructure:after});
     assert.ok(lines.some(line=>line.includes('1행 2열 계산식 “=2+3” → “=1+4”')),format+' '+lines.join('\n'));
     assert.ok(lines.some(line=>line.includes('1행 1열 저장 너비 25.4 → 50.8 mm')),format+' '+lines.join('\n'));
    }finally{reopened.free();}
   }finally{old.free();}
  }
 }finally{source.free();}
});

test('table change comparison retains identical tables at their original addresses before considering moves',()=>{
 const result=describeAgentChanges(receipt([table(0,'같은 내용'),table(1,'같은 내용')],[table(0,'수정'),table(1,'같은 내용')]));
 assert.deepEqual(result,['1구역 1문단 표 (1번) (1행 × 1열) · 내용 1셀 · 1행 1열 변경','1구역 1문단 표 (1번) · 1행 1열 “같은 내용” → “수정”']);
 assert.deepEqual(describeAgentChanges(receipt([table(0,'같은 내용'),table(1,'같은 내용')],[table(1,'같은 내용'),table(2,'같은 내용')])),[]);
});

test('configured split shows the new section settings and preserves shifted section identities',()=>{
 const base=receipt([],[]),source={index:0,page:{width:59528,landscape:false},pageBorderInclusion:{editable:true,entries:[]}};
 const later={index:1,page:{width:41953,landscape:false}};
 base.sectionSplit={sourceSection:0};
 base.beforeStructure!.sections=[source,later];
 base.afterStructure!.sections=[source,{...source,index:1,page:{width:59528,landscape:true},
  pageBorderInclusion:{editable:true,entries:[{kind:'both',headerInside:true,footerInside:false}]}},{...later,index:2}];
 assert.deepEqual(describeAgentChanges(base),['구역 수 2개 → 3개','새 구역 2 추가 · 용지·여백, 쪽 테두리 머리말·꼬리말 포함 변경','2구역 · 방향 세로 → 가로']);
});

test('merged or removed sections do not appear as unrelated page changes',()=>{
 const base=receipt([],[]),first={index:0,page:{width:59528,landscape:false}},second={index:1,page:{width:41953,landscape:false}},third={index:2,page:{width:39000,landscape:true}};
 base.sectionRemoval={removedSection:1,reason:'merge'};
 base.beforeStructure!.sections=[first,second,third];
 base.afterStructure!.sections=[first,{...third,index:1}];
 assert.deepEqual(describeAgentChanges(base),['구역 수 3개 → 2개','2구역을 1구역에 합침']);
});

test('section comparison shows the whole table move and its inherited tab spacing', () => {
  const original = { ...table(1, '보존할 셀'), section: 1, id: 's1p1t0' };
  const moved = table(2, '보존할 셀');
  original.cells[0].paragraphProperties = { defaultTabSpacing: 12000 };
  moved.cells[0].paragraphProperties = { defaultTabSpacing: 4000 };
  const result = receipt([original], [moved]);
  const first = { index: 0, page: {}, defaultTabSpacingPt: 20 };
  const second = { index: 1, page: {}, defaultTabSpacingPt: 60 };
  result.beforeStructure!.sections = [first, second];
  result.beforeStructure!.paragraphs = ['s0p0', 's0p1', 's1p0', 's1p1']
    .map(id => ({ id, characters: {}, paragraph: {} }));
  result.afterStructure!.sections = [first];
  result.sectionRemoval = { removedSection: 1, reason: 'merge' };
  assert.deepEqual(describeAgentChanges(result), [
    '구역 수 2개 → 1개',
    '2구역을 1구역에 합침',
    '2구역 2문단 표 (1번) → 1구역 3문단 표 (1번) 이동 (1행 × 1열)',
    '1구역 3문단 표 (1번) · 기본 탭 60 → 20pt',
  ]);
});

test('section comparison reports millimeter differences and ignores view-time editability',()=>{
 const base=receipt([],[]),page={width:59528,height:84189,landscape:false,marginTop:4252};
 base.beforeStructure!.sections=[{index:0,page,pageBorderInclusion:{editable:false,entries:[]}}];
 base.afterStructure!.sections=[{index:0,page:{...page,marginTop:6236},pageBorderInclusion:{editable:true,entries:[]}}];
 assert.deepEqual(describeAgentChanges(base),['1구역 · 위 여백 15 → 22 mm']);
});

test('page-border comparison groups identical changes and names the changed parity otherwise',()=>{
 const compare=(next:(entry:{kind:'both'|'even'|'odd';headerInside:boolean;footerInside:boolean})=>typeof entry)=>{
  const result=receipt([],[]);
  const entries=(['both','even','odd'] as const).map(kind=>({kind,headerInside:false,footerInside:true}));
  result.beforeStructure!.sections=[{index:0,page:{},pageBorderInclusion:{editable:true,entries}}];
  result.afterStructure!.sections=[{index:0,page:{},pageBorderInclusion:{editable:true,entries:entries.map(next)}}];
  return describeAgentChanges(result);
 };
 assert.deepEqual(compare(entry=>({...entry,headerInside:true,footerInside:false})),[
  '1구역 · 쪽 테두리 머리말·꼬리말 포함 (양쪽) · 머리말 제외 → 포함, 꼬리말 포함 → 제외',
 ]);
 assert.deepEqual(compare(entry=>entry.kind==='odd'?{...entry,headerInside:true}:entry),[
  '1구역 · 쪽 테두리 머리말·꼬리말 포함 (홀수 쪽) · 머리말 제외 → 포함',
 ]);
});

test('stored master comparison reports verified text, position, color and first-page visibility',()=>{
 const result=receipt([],[]);
 const old:AgentMasterPage={kind:'both',text:'초안',textTruncated:false,xMm:6.22,yMm:7.43,fontSizePt:18,color:'#996633',
  bold:true,italic:false,underline:null,editable:true,paragraphCount:1,controlCount:0};
 const odd={...old,kind:'odd' as const,text:'홀수 쪽 원문'};
 result.beforeStructure!.sections=[{index:0,page:{},masterPages:{editable:true,pages:[old,odd],hiddenOnFirstPage:false}}];
 result.afterStructure!.sections=[{index:0,page:{},masterPages:{editable:true,pages:[{...old,text:'확정\n검토',xMm:8,color:'#334455'}],hiddenOnFirstPage:true}}];
 assert.deepEqual(describeAgentChanges(result),[
  '1구역 · 저장된 바탕쪽 (양쪽 기본) · 문구 “초안” → “확정↵검토”, 가로 위치 6.22 → 8 mm, 글자색 #996633 → #334455',
  '1구역 · 저장된 바탕쪽 (홀수 쪽) 삭제 · “홀수 쪽 원문”',
  '1구역 · 첫 쪽 바탕쪽 표시 → 숨김',
 ]);
});

test('reference review identifies both source tables and shows unit values instead of wire properties',()=>{
 const review={request:'검수',document:{name:'test.hwpx',nodes:[]},tableLocations:[table(0,'앞'),table(1,'뒤')],shapeFills:{},referenceNames:['근거'],operations:[]};
 assert.deepEqual(describeReferenceOperation({kind:'attach_table',target:'s0p0t0',nextTarget:'s0p1t0'},review),{
  heading:'1구역 1문단 표 (1번)에 다음 표 붙이기',description:'붙일 표 · 1구역 2문단 표 (1번)',
 });
 assert.deepEqual(describeReferenceOperation({kind:'set_page_setup',section:0,properties:{landscape:true,marginTopMm:22}},review),
  {heading:'1구역 · 용지·여백',description:'방향 가로\n위 여백 22 mm'});
});

test('a checked nested field-gap resize shows the exact change and no protected or sibling text',()=>{
 const leftValue='승인 원본 😀 '.repeat(40),rightValue='반려 원본 🧾';
 const firstText=`B${leftValue}e초안😀t${rightValue}a END`;
 const editedText=firstText.replace('초안😀','검토📝 완료');
 const start=[...`B${leftValue}e`].length,end=start+3,delta=3;
 const owner='s0p1t0c1p1t0',paragraph=1,following='보호되는 다음 문단',other='다른 셀';
 const target:NestedTable={id:owner,section:0,paragraph:1,control:0,ancestors:[{controlIndex:0,cellIndex:1,cellParaIndex:1}],
  rows:2,columns:2,cells:[
   {index:0,row:0,column:0,rowSpan:1,columnSpan:1,text:other,editable:true},
   {index:1,row:0,column:1,rowSpan:2,columnSpan:1,text:firstText+'\n'+following,editable:false,clickHereFieldIds:[5,7,6],
    paragraphs:[{index:paragraph,text:firstText,editableFrom:end+[...rightValue].length+3,
      editableBetweenFields:{start,end},formatSpans:[{start:0,end:start},{start,end},{start:end,end:[...firstText].length}]},
    {index:2,text:following}]},
  ]};
 const before={...structure([]),nestedTables:[target]},after=structuredClone(before);
 const afterCell=after.nestedTables[0].cells[1],afterParagraph=afterCell.paragraphs![0];
 afterCell.text=editedText+'\n'+following;afterParagraph.text=editedText;
 afterParagraph.editableBetweenFields!.end+=delta;afterParagraph.editableFrom!+=delta;
 afterParagraph.formatSpans![1].end+=delta;afterParagraph.formatSpans![2].start+=delta;afterParagraph.formatSpans![2].end+=delta;
 after.nestedTables[0].cells[0].text='다른 셀 수정';
 const operation={kind:'set_table_cell' as const,target:owner,row:0,column:1,paragraph,originalText:firstText,text:editedText};
 const review={request:'검수',document:{name:'test.hwpx',nodes:[]},tableLocations:[target],shapeFills:{},referenceNames:[],operations:[operation],
  verifiedStructure:{before,after}};
 const detail=describeReferenceOperation(operation,review);
 assert.match(detail.heading,/중첩 표.*1행 2열.*2번째 문단.*두 누름틀 사이 문구/u);
 assert.match(detail.description!,new RegExp(`${start+1}번째 글자부터 3자 → 6자`,'u'));
 assert.match(detail.description!,/앞 경계 “e” · 뒤 경계 “t” · 누름틀 2개와 기존 글자 서식 유지/u);
 assert.match(detail.description!,/변경 전\n초안😀\n\n변경 후\n검토📝 완료$/u);
 assert.doesNotMatch(detail.description!,/승인 원본|반려 원본|보호되는 다음 문단|END/u);
 const lines=describeStructureChanges({beforeStructure:before,afterStructure:after,reviewedCellTexts:[detail.reviewedCellText!]});
 assert.equal(lines.length,2);
 assert.match(lines[0],/내용 2셀 · 1행 1열, 1행 2열/u);
 assert.match(lines[1],/1행 1열 “다른 셀” → “다른 셀 수정”/u);
 assert.doesNotMatch(lines.join('\n'),/승인 원본|반려 원본|보호되는 다음 문단|END/u);
 const wrong=structuredClone(review);
 wrong.verifiedStructure.after.nestedTables[0].cells[1].clickHereFieldIds=[5,8,6];
 assert.equal(describeReferenceOperation(operation,wrong).reviewedCellText,undefined);
 wrong.verifiedStructure=structuredClone(review.verifiedStructure);
 wrong.verifiedStructure.after.nestedTables[0].cells[1].paragraphs![0].editableBetweenFields!.end--;
 assert.equal(describeReferenceOperation(operation,wrong).reviewedCellText,undefined);
 const withoutWitness=describeReferenceOperation(operation,{...review,verifiedStructure:undefined});
 assert.match(withoutWitness.description!,/승인 원본/u);
});

test('HWP and HWPX page hide approval compares saved changes before any live edit', {
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!);
 const {default:init,HwpDocument}=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await init({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const fixture=HwpDocument.createEmpty();
 try{
  fixture.createBlankDocument();
  fixture.insertText(0,0,0,'첫째 쪽');
  assert.equal(JSON.parse(fixture.insertPageBreak(0,0,4)).paraIdx,1);
  fixture.insertText(0,1,0,'둘째 쪽');
  assert.equal(JSON.parse(fixture.setPageHide(0,1,true,false,false,true,false,false)).ok,true);
  const op={kind:'set_page_hide',target:'s0p1',properties:{hideHeader:false,hideFooter:true,hideBorder:true}} as const;
  const source={id:'ref',name:'synthetic.txt',text:'synthetic',characters:9,sha256:'0'.repeat(64)};
  for(const format of ['hwp','hwpx'] as const){
   const seed=format==='hwp'?fixture.exportHwp():fixture.exportHwpx();
   const original=new HwpDocument(seed),copy=new HwpDocument(seed);
   try{
    const before=readStructure(original);
    const bytes=()=>format==='hwp'?original.exportHwp():original.exportHwpx();
    const unchanged=bytes();
    const base:Snapshot={name:`synthetic.${format}`,revision:'r1',limitations:[],structure:before,
     nodes:[{id:'s0p0',section:0,paragraph:0,text:'첫째 쪽',editable:true},{id:'s0p1',section:0,paragraph:1,text:'둘째 쪽',editable:false}]};
    const operations=validateEditOperations([op],base);
    executeDocumentOperations(copy,base,operations);
    const artifact=format==='hwp'?copy.exportHwpWithReport():copy.exportHwpxWithReport();
    let after:Structure;
    try{
     const saved=artifact.takeBytes();
     verifyPreservedExport(copy,saved,format,artifact.contentLoss(),data=>new HwpDocument(data));
     const reopened=new HwpDocument(saved);
     try{after=readStructure(reopened);}finally{reopened.free();}
    }finally{artifact.free();}
    assert.deepEqual(before.paragraphs[0].pageHide,after.paragraphs[0].pageHide);
    assert.deepEqual(after.paragraphs.map(p=>p.pageIndex),[0,1]);
    const body='첫째 쪽\n둘째 쪽';
    const completed={...receipt([],[]),before:body,after:body,beforeStructure:before,afterStructure:after};
    const hiddenLines=(result:Receipt)=>describeAgentChanges(result).filter(line=>line.includes('감추기'));
    assert.deepEqual(hiddenLines(completed),['2쪽 · 머리말 감추기 켜짐 → 꺼짐','2쪽 · 꼬리말 감추기 꺼짐 → 켜짐']);
    assert.deepEqual(hiddenLines({...completed,afterStructure:before}),[]);
    const moved={...after,paragraphs:after.paragraphs.map(p=>p.id===op.target?{...p,pageIndex:2}:p)};
    assert.deepEqual(hiddenLines({...completed,afterStructure:moved}),[]);
    assert.deepEqual(hiddenLines({...completed,after:body+'\n새 문단'}),[]);
    for(const approve of [false,true]){
     const events:string[]=[];
     const options:RunOptions={runId:'test',model:{id:'synthetic',label:'synthetic',adapterId:'openai-compatible',endpoint:'http://127.0.0.1:1',model:'synthetic'},
      context:{request:'둘째 쪽 감추기 설정',document:base,references:[source],history:[]},signal:new AbortController().signal,
      port:{generate:async()=>({message:'설정',sourceIds:[source.id],operations})},isCurrent:()=>true,state(){},
      createDocument:async()=>assert.fail('unexpected document'),
      editor:{snapshot:()=>base,revision:()=>base.revision,
       async preflight(_base,_proposal,structure){events.push('preflight');assert.equal(structure,true);return {before,after};},
       async apply(){events.push('apply');return {runId:'test',beforeRevision:'r1',afterRevision:'r2',before:'',after:'',operationCount:1};}},
      async reviewReferenceChanges(review){
       events.push('review');assert.deepEqual(bytes(),unchanged);
       assert.deepEqual(describeReferenceOperation(op,review),{heading:'2쪽 · 감추기',
        description:'머리말 감추기 켜짐 → 꺼짐\n꼬리말 감추기 꺼짐 → 켜짐'});
       assert.equal(describeReferenceOperation(op,{...review,verifiedStructure:{before,after:before}}).description,'저장된 감추기 설정 변경 없음');
       const moved={...after,paragraphs:after.paragraphs.map(p=>p.id===op.target?{...p,pageIndex:2}:p)};
       assert.match(describeReferenceOperation(op,{...review,verifiedStructure:{before,after:moved}}).description!,/테두리 감추기 켜기/u);
       return approve;
      }};
     if(approve)assert.equal((await runOnce(options)).receipt?.operationCount,1);
     else await assert.rejects(runOnce(options));
     assert.deepEqual(events,approve?['preflight','review','apply']:['preflight','review']);
    }
    assert.deepEqual(bytes(),unchanged);
   }finally{original.free();copy.free();}
  }
 }finally{fixture.free();}
});
