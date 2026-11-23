import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {runOnce} from '../src/mvp/run-once.ts';
import {readReferences} from '../src/mvp/references.ts';
import type {Snapshot} from '../src/mvp/model.ts';

const base:Snapshot={revision:'g1:1',name:'열린.hwp',nodes:[{id:'s0p0',section:0,paragraph:0,text:'before',editable:true}],limitations:[]};
const model={id:'m',adapterId:'openai-compatible' as const,label:'test',endpoint:'http://127.0.0.1',modelId:'test'};
const edit={message:'제안',sourceIds:[],operations:[{kind:'replace_body_text',target:'s0p0',start:0,count:6,text:'after'}]};
function harness(){
 let revision=base.revision,applies=0,calls=0,current=true;
 const controller=new AbortController();
 let release!:(value:unknown)=>void;const pending=new Promise(resolve=>release=resolve);
 const editor={snapshot:()=>({...base,revision}),apply:async()=>{applies++;return {runId:'r',beforeRevision:base.revision,afterRevision:'g1:2',before:'before',after:'after',operationCount:1};}};
 const options={runId:'r',context:{request:'edit',document:base,references:[],history:[]},model,editor,port:{generate:async()=>{calls++;return pending;}},signal:controller.signal,isCurrent:()=>current,createDocument:async()=>editor,state:()=>{}};
 return {options,release,controller,setRevision:()=>revision='g1:2',navigate:()=>current=false,counts:()=>({calls,applies})};
}
test('단일 Agent는 한 번 호출하고 검증 후 실제 적용 결과를 반환한다',async()=>{
 const h=harness(),result=runOnce(h.options);h.release(edit);
 assert.equal((await result).receipt?.operationCount,1);assert.deepEqual(h.counts(),{calls:1,applies:1});
});
test('취소/업무 전환/늦은 응답/잘못된 명령은 적용·자동 재시도하지 않는다',async()=>{
 for(const scenario of ['cancel','navigate','stale','malformed']){
  const h=harness(),result=runOnce(h.options);
  if(scenario==='cancel')h.controller.abort();if(scenario==='navigate')h.navigate();if(scenario==='stale')h.setRevision();
  h.release(scenario==='malformed'?{...edit,operations:[{kind:'arbitrary_write'}]}:edit);
  await assert.rejects(result);assert.deepEqual(h.counts(),{calls:1,applies:0});
 }
});
test('지원하지 않는 작업의 설명만 있는 응답은 문서를 변경하지 않는다',async()=>{
 const h=harness(),result=runOnce(h.options);h.release({message:'표 편집은 아직 지원하지 않습니다.',sourceIds:[],operations:[]});
 assert.equal((await result).receipt,undefined);assert.equal(h.counts().applies,0);
});
test('참고자료를 읽은 응답은 출처를 명시하지 않아도 승인한 정확한 변경만 적용한다',async()=>{
 for(const mode of ['missing','cancel','stale','abort','approve']){
  const h=harness();
  const context={...h.options.context,references:[{id:'ref',name:'검수 자료.txt',text:'검수 내용',characters:5,sha256:'0'.repeat(64)}]};
  let reviews=0;
  const result=runOnce({...h.options,context,
   ...(mode==='missing'?{}:{reviewReferenceChanges:async(review)=>{
    reviews++;
    assert.deepEqual(review.referenceNames,['검수 자료.txt']);
    assert.deepEqual(review.operations,edit.operations);
    assert.equal(h.counts().applies,0);
    assert.doesNotMatch(JSON.stringify(review),/검수 내용/);
    if(mode==='stale')h.setRevision();
    if(mode==='abort')h.controller.abort();
    return mode!=='cancel';
   }}),
  });
  h.release(edit);
  if(mode==='approve')assert.equal((await result).receipt?.operationCount,1);
  else await assert.rejects(result);
  assert.equal(reviews,mode==='missing'?0:1);
  assert.equal(h.counts().applies,mode==='approve'?1:0);
 }
});
test('표 편집 승인 화면에는 사본에서 먼저 검증한 결과를 전달하고 승인이 없으면 적용하지 않는다',async()=>{
 const before={sections:[{index:0,page:{}}],paragraphs:[],tables:[],unsupportedControls:[]};
 const after={...before,tables:[{id:'s0p1t0',section:0,paragraph:1,control:0,rows:1,columns:1,cells:[]}]};
 const proposal={message:'표 편집 제안',sourceIds:[],operations:[{kind:'create_table',after:'s0p0',resultId:'newTable',rows:[['항목']]}]};
 for(const mode of ['refuse','approve','invalid']){
  const h=harness(),events:string[]=[];
  const context={...h.options.context,document:{...base,structure:before},references:[{id:'ref',name:'검수 자료',text:'검수 원문',characters:5,sha256:'0'.repeat(64)}]};
  const editor={...h.options.editor,preflight:async(_base:Snapshot,_proposal:unknown,includeStructure?:boolean)=>{
   events.push('preflight');assert.equal(includeStructure,true);
   if(mode==='invalid')throw Error('사본 검사 실패');return {before,after};
  }};
  const result=runOnce({...h.options,context,editor,reviewReferenceChanges:async review=>{
   events.push('review');assert.deepEqual(review.verifiedStructure,{before,after});assert.equal(h.counts().applies,0);
   return mode==='approve';
  }});
  h.release(proposal);
  if(mode==='approve')assert.equal((await result).receipt?.operationCount,1);
  else await assert.rejects(result);
  assert.deepEqual(events,mode==='invalid'?['preflight']:['preflight','review']);
  assert.equal(h.counts().applies,mode==='approve'?1:0);
 }
});
test('HWP 셀 미주 저장 스타일은 사본 조판과 저장 증거를 모델 요청보다 먼저 확인한다',async()=>{
 const target='s0p1t0',originalText='가😀나다라',selectedText='😀나',styleName='문서 강조',fingerprint='a'.repeat(64);
 const position={target,page:0,row:0,column:0,noteIndex:0,paragraph:0} as const;
 const source={...position,owner:{section:0,parent:1,control:0,path:[{controlIndex:0,cellIndex:0,cellParaIndex:0}]},
  fingerprint,textFingerprint:createHash('sha256').update(originalText).digest('hex'),firstOffset:2,pageCount:1};
 const structure={sections:[],paragraphs:[],tables:[],unsupportedControls:[],styles:[{id:4,name:styleName,type:1}],
  storedCharacterStyles:{4:{styleId:4,definitionSha256:'b'.repeat(64)}}} as Snapshot['structure'];
 const operation={kind:'apply_cell_endnote_character_style',...position,originalText,originalFingerprint:fingerprint,
  storedStyle:{styleId:4,start:1,count:2,originalText:selectedText}} as const;
 const request=`1쪽 표 ${target}의 1행 1열 셀 첫 번째 미주 첫 번째 문단 "${originalText}"에서 "${selectedText}"에 저장 글자 스타일 "${styleName}"을 적용해 주세요.`;
 const generation={message:'선택한 미주 글자 스타일을 확인했습니다.',sourceIds:[],operations:[operation]};
 for(const mode of ['copy-failed','wrong-copy','foreign-reference','stale-copy','cancel','approved','hwpx']){
  const h=harness(),events:string[]=[];
  const sourceFormat=mode==='hwpx'?'hwpx':'hwp';
  const document={...base,sourceFormat,structure,cellEndnoteStyleSources:{[`${target}:r0c0n0p0`]:source}} as Snapshot;
  const references=mode==='foreign-reference'?[{id:'outside',name:'다른 문서',text:'외부 원문',characters:5,sha256:'0'.repeat(64)}]:[];
  const editor={...h.options.editor,preflight:async(_base:Snapshot,next:unknown,includeStructure?:boolean)=>{
   events.push('copy');
   assert.equal(includeStructure,true);
   assert.deepEqual((next as typeof generation).operations,[operation]);
   if(mode==='copy-failed')throw Error('사본 조판 검사 실패');
   if(mode==='stale-copy')h.setRevision();
   return {before:structure!,after:structure!,cellEndnoteStyle:{...position,column:mode==='wrong-copy'?1:0,originalText,selectedText,styleName}};
  }};
  const options={...h.options,context:{request,document,references,history:[]},editor,
   port:{generate:async(input:typeof h.options.context)=>{
    events.push('model');
    assert.deepEqual(input.document.nodes,[]);
    assert.deepEqual(input.references,[]);
    assert.deepEqual(input.history,[]);
    assert.equal(input.document.sourceFormat,sourceFormat);
    return generation;
   }},
   reviewReferenceChanges:async()=>{
    events.push('review');
    assert.equal(h.counts().applies,0);
    return mode!=='cancel';
   },
  };
  const result=runOnce(options);
  if(mode==='approved'||mode==='hwpx')assert.equal((await result).receipt?.operationCount,1);
  else await assert.rejects(result);
  assert.deepEqual(events,mode==='foreign-reference'?[]:mode==='hwpx'?['model','copy','review']:
   mode==='approved'||mode==='cancel'?['copy','model','copy','review']:['copy'],mode);
  assert.equal(h.counts().applies,Number(mode==='approved'||mode==='hwpx'),mode);
 }
});
const txt={kind:'file',name:'자료.txt',queryPermission:async()=>'granted',getFile:async()=>new File(['disk'],'자료.txt')};
const folder=(children:any[]=[])=>({kind:'directory',name:'root',queryPermission:async()=>'granted',async *entries(){for(const h of children)yield [h.name,h];}});
test('참고 자료 중복 제거·다른 업무 차단·최신 열린 내용 우선',async()=>{
 const root=folder([txt]);const folders:any=[{id:'f',workspaceId:'w',name:'root',handle:root}];
 const refs:any=[{id:'f',rootId:'f',workspaceId:'w',path:'root',handle:root},{id:'f/root/자료.txt',rootId:'f',workspaceId:'w',path:'root/자료.txt',handle:txt}];
 const signal=new AbortController().signal;
 const result=await readReferences(refs,folders,'w',async()=>'',signal,async()=>({text:'미저장 최신 문서',revision:'v2'}));
 assert.equal(result.length,1);assert.equal(result[0].text,'미저장 최신 문서');assert.match(result[0].limitation!,/v2/);assert.equal(result[0].sha256.length,64);
 await assert.rejects(readReferences(refs,folders,'foreign',async()=>'',signal),/다른 업무/);
});
test('참고 폴더 미지원 형식·깊이·취소는 조용한 누락 없이 실패한다',async()=>{
 const signal=new AbortController().signal;
 const invoke=(root:any,s=signal)=>readReferences([{id:'f',rootId:'f',workspaceId:'w',path:'root',handle:root}],[{id:'f',workspaceId:'w',name:'root',handle:root}], 'w',async()=>'',s);
 await assert.rejects(invoke(folder([{...txt,name:'binary.exe'}])),/미지원/);
 let nested:any=txt;for(let i=0;i<23;i++)nested=folder([nested]);
 await assert.rejects(invoke(nested),/20단계/);
 const c=new AbortController();c.abort();await assert.rejects(invoke(folder(),c.signal),{name:'AbortError'});
});
