import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import test from 'node:test';
import {createInstitutionTemplateCopy,inspectInstitutionTemplate} from '../src/adapters/rhwp/institution-template-copy.ts';
import {readHwpReferenceText} from '../src/adapters/rhwp/reference-locations.ts';
import {readStructure} from '../src/adapters/rhwp/structure.ts';
import {institutionMixedHeaderFixture,institutionMultipleMixedMarkersFixture,institutionTwoParagraphStoryFixture,institutionBody,mixedHeaderText,mixedFooterText,
 multipleHeaderText,multipleFooterText,paragraphFormHeader,paragraphFormFooter,untouchedFooter} from '../scripts/lib/institution-mixed-header-fixture.mjs';

test('a mixed-style single-paragraph institution header and odd footer preserve all runs, owning definitions and other text after saving both formats',{
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!),wasm=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await wasm.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const {HwpDocument}=wasm,seed=institutionMixedHeaderFixture(HwpDocument);
 const values={부서:'지원과',안내:'주간 서류 확인 😀'};
 const shapes=(doc:any,at:readonly [number,boolean,number],text:string)=>Array.from(text,(_,index)=>
  JSON.parse(doc.getCharPropertiesInHeaderFooter(...at,0,index)));
 try{
  for(const format of ['hwp','hwpx']){
   const bytes:Uint8Array=format==='hwp'?seed.exportHwp():seed.exportHwpx(),unchanged=Uint8Array.from(bytes),name='혼합 기관 양식.'+format;
   assert.deepEqual(inspectInstitutionTemplate(HwpDocument,bytes,name),[{name:'부서',draft:false},{name:'안내',draft:true}]);
   const source=new HwpDocument(bytes),copy=new HwpDocument(createInstitutionTemplateCopy(HwpDocument,bytes,name,values));
   try{
    for(const [header,parity,text,marker,replacement] of [
     [true,0,mixedHeaderText,'{{부서}}',values.부서],
     [false,2,mixedFooterText,'{{본문:안내}}',values.안내],
    ] as const){
     const at=[0,header,parity] as const;
     const start=Array.from(text.slice(0,text.indexOf(marker))).length,end=start+Array.from(marker).length;
     const expected=text.replace(marker,replacement),before=shapes(source,at,text),old=JSON.parse(source.getHeaderFooter(...at));
     assert.equal(old.text,text);assert.equal(JSON.parse(source.getAgentHeaderFooter(...at)).editable,false);
     assert.ok(new Set(before.map(shape=>shape.charShapeId)).size>1);
     assert.deepEqual(JSON.parse(copy.getHeaderFooter(...at)),{...old,text:expected});
     const sameRun=Array.from(replacement,()=>before[start]);
     assert.deepEqual(shapes(copy,at,expected),[...before.slice(0,start),...sameRun,...before.slice(end)]);
     assert.equal(copy.getParaPropertiesInHf(...at,0),source.getParaPropertiesInHf(...at,0));
    }
    assert.equal(JSON.parse(copy.getHeaderFooter(0,false,1)).text,untouchedFooter);
    assert.equal(copy.getTextRange(0,0,0,copy.getParagraphLength(0,0)),institutionBody);
   }finally{copy.free();source.free();}
   assert.deepEqual(bytes,unchanged);

   class ProtectedOriginal {
    constructor(input:Uint8Array){
     const doc=new HwpDocument(input),metadata=JSON.parse(doc.getDocumentMetadata());
     doc.getDocumentMetadata=()=>JSON.stringify({...metadata,editable:false});
     return doc;
    }
   }
   assert.throws(()=>inspectInstitutionTemplate(ProtectedOriginal,bytes,name),/편집 권한/u);
   assert.throws(()=>createInstitutionTemplateCopy(ProtectedOriginal,bytes,name,values),/편집 권한/u);
   assert.deepEqual(bytes,unchanged);
  }
 }finally{seed.free();}
 for(const mode of ['split-style','multiple-paragraphs','field','multiple-markers','duplicate']){
  const original=institutionMixedHeaderFixture(HwpDocument,mode);
  try{
   for(const format of ['hwp','hwpx']){
    const bytes:Uint8Array=format==='hwp'?original.exportHwp():original.exportHwpx(),unchanged=Uint8Array.from(bytes),name='제한 양식.'+format;
    assert.throws(()=>inspectInstitutionTemplate(HwpDocument,bytes,name),/머리말·꼬리말 항목|머리말·꼬리말의 원문/u,`${format} ${mode}`);
    assert.throws(()=>createInstitutionTemplateCopy(HwpDocument,bytes,name,values),undefined,`${format} ${mode}`);
    assert.deepEqual(bytes,unchanged);
   }
  }finally{original.free();}
 }
});

test('two mixed-style story markers keep their shapes both within a shared run and across independent runs',{
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!),wasm=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await wasm.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const {HwpDocument}=wasm,seed=institutionMultipleMixedMarkersFixture(HwpDocument),bad=institutionMultipleMixedMarkersFixture(HwpDocument,true);
 const values={부서:'지원😀과',문서번호:'문서 137654',안내:'자료를 함께 확인해 주세요.'};
 const shapes=(doc:any,at:readonly [number,boolean,number],text:string)=>Array.from(text,(_,index)=>doc.getCharPropertiesInHeaderFooter(...at,0,index));
 try{
  for(const format of ['hwp','hwpx']){
   const exportBytes=(doc:any):Uint8Array=>format==='hwp'?doc.exportHwp():doc.exportHwpx();
   const original=exportBytes(seed),unchanged=original.slice(),name='복수 항목.'+format;
   assert.deepEqual(inspectInstitutionTemplate(HwpDocument,original,name),[
    {name:'부서',draft:false},{name:'문서번호',draft:false},{name:'안내',draft:true},
   ]);
   const before=new HwpDocument(original),after=new HwpDocument(createInstitutionTemplateCopy(HwpDocument,original,name,values));
   try{
    for(const [header,parity,text,markers] of [
     [true,0,multipleHeaderText,[['{{부서}}',values.부서],['{{문서번호}}',values.문서번호]]],
     [false,2,multipleFooterText,[['{{본문:안내}}',values.안내],['{{부서}}',values.부서]]],
    ] as const){
     const at=[0,header,parity] as const;
     const source=JSON.parse(before.getHeaderFooter(...at));
     const expectedShapes=shapes(before,at,text);
     let expectedText=text;
     for(const [marker,replacement] of [...markers].reverse()){
      const start=Array.from(text.slice(0,text.indexOf(marker))).length;
      expectedShapes.splice(start,marker.length,...Array.from(replacement,()=>expectedShapes[start]));
      expectedText=expectedText.replace(marker,replacement);
     }
     assert.deepEqual(JSON.parse(after.getHeaderFooter(...at)),{...source,text:expectedText});
     assert.deepEqual(shapes(after,at,expectedText),expectedShapes);
     assert.equal(after.getParaPropertiesInHf(...at,0),before.getParaPropertiesInHf(...at,0));
    }
    assert.equal(after.getHeaderFooter(0,false,1),before.getHeaderFooter(0,false,1));
    assert.equal(after.getTextRange(0,0,0,after.getParagraphLength(0,0)),institutionBody);
   }finally{before.free();after.free();}
   assert.deepEqual(original,unchanged);
   const unsafe=exportBytes(bad);
   assert.throws(()=>inspectInstitutionTemplate(HwpDocument,unsafe,name),/같은 글자 모양/u);
   assert.throws(()=>createInstitutionTemplateCopy(HwpDocument,unsafe,name,values),/같은 글자 모양/u);
  }
 }finally{seed.free();bad.free();}
});

test('a two-paragraph form story verifies each paragraph, keeps parity and preserves the shape of each marked span', {
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async context=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!),wasm=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await wasm.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const {HwpDocument}=wasm;
 if(typeof HwpDocument.prototype.getInstitutionHeaderFooterParagraphs!=='function')return context.skip('requires verified form paragraph evidence');
 const seed=institutionTwoParagraphStoryFixture(HwpDocument);
 const unsafe=['split-marker','field'].map(kind=>institutionTwoParagraphStoryFixture(HwpDocument,kind));
 const values={부서:'복지🎉사업팀',문서번호:'2026-01',안내:'서류 제출 일정을 확인해 주세요.'};
 const stories=[[true,0,paragraphFormHeader,['부서','문서번호']],[false,2,paragraphFormFooter,['안내','부서']]] as const;
 try{
  for(const format of ['hwp','hwpx']){
   const input:Uint8Array=format==='hwp'?seed.exportHwp():seed.exportHwpx(),beforeBytes=input.slice(),name='두 문단.'+format;
   assert.deepEqual(inspectInstitutionTemplate(HwpDocument,input,name),[
    {name:'부서',draft:false},{name:'문서번호',draft:false},{name:'안내',draft:true},
   ]);
   const before=new HwpDocument(input),after=new HwpDocument(createInstitutionTemplateCopy(HwpDocument,input,name,values));
   try{
    for(const [header,parity,texts,fields] of stories){
     const at=[0,header,parity] as const;
     const expected=texts.map((text,index)=>text.replace(/\{\{[^}]+\}\}/u,values[fields[index]]));
     assert.deepEqual(JSON.parse(after.getHeaderFooter(...at)),{...JSON.parse(before.getHeaderFooter(...at)),text:expected.join('\n')});
     for(const [paragraph,text] of texts.entries()){
      const token=/\{\{[^}]+\}\}/u.exec(text)!,offset=Array.from(text.slice(0,token.index)).length;
      const read=(doc:any,value:string)=>Array.from(value,(_,index)=>doc.getCharPropertiesInHeaderFooter(...at,paragraph,index));
      const originalShapes=read(before,text);
      originalShapes.splice(offset,token[0].length,...Array.from(values[fields[paragraph]],()=>originalShapes[offset]));
      assert.deepEqual(read(after,expected[paragraph]),originalShapes);
      assert.equal(after.getParaPropertiesInHf(...at,paragraph),before.getParaPropertiesInHf(...at,paragraph));
     }
    }
    assert.equal(after.getHeaderFooter(0,false,1),before.getHeaderFooter(0,false,1));
    assert.equal(after.getTextRange(0,0,0,after.getParagraphLength(0,0)),institutionBody);
   }finally{before.free();after.free();}
   assert.deepEqual(input,beforeBytes);
   for(const original of unsafe){
    const restricted:Uint8Array=format==='hwp'?original.exportHwp():original.exportHwpx();
    assert.throws(()=>inspectInstitutionTemplate(HwpDocument,restricted,name),/머리말·꼬리말/u);
    assert.throws(()=>createInstitutionTemplateCopy(HwpDocument,restricted,name,values),/머리말·꼬리말/u);
   }
  }
 }finally{seed.free();for(const item of unsafe)item.free();}
});

test('header-only form markers and parity-specific footers survive both native formats and unsupported marked stories refuse a copy', {
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!),wasm=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await wasm.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const seed=wasm.HwpDocument.createEmpty();
 try{
  seed.createBlankDocument();seed.insertText(0,0,0,'보존할 본문');
  seed.createHeaderFooter(0,true,0);seed.insertTextInHeaderFooter(0,true,0,0,0,'발신 {{기관명}}');
  seed.createHeaderFooter(0,false,2);seed.insertTextInHeaderFooter(0,false,2,0,0,'담당 {{기관명}} · {{본문:안내}}');
  seed.createHeaderFooter(0,false,1);seed.insertTextInHeaderFooter(0,false,1,0,0,'짝수 쪽 보존');
  for(const format of ['hwp','hwpx']){
   const bytes=(doc:any)=>format==='hwp'?doc.exportHwp():doc.exportHwpx(),initial=bytes(seed),original=Uint8Array.from(initial),name='기관.'+format;
   assert.deepEqual(inspectInstitutionTemplate(wasm.HwpDocument,initial,name),[{name:'기관명',draft:false},{name:'안내',draft:true}]);
   const filled=createInstitutionTemplateCopy(wasm.HwpDocument,initial,name,{기관명:'행정과',안내:'서류 제출'});
   const doc=new wasm.HwpDocument(filled);
   try{
    assert.equal(JSON.parse(doc.getHeaderFooter(0,true,0)).text,'발신 행정과');
    assert.equal(JSON.parse(doc.getHeaderFooter(0,false,2)).text,'담당 행정과 · 서류 제출');
    assert.equal(JSON.parse(doc.getHeaderFooter(0,false,1)).text,'짝수 쪽 보존');
    assert.equal(doc.getTextRange(0,0,0,doc.getParagraphLength(0,0)),'보존할 본문');
    assert.deepEqual(initial,original);
   }finally{doc.free();}
  }
  seed.insertText(0,0,0,'{{기관명}} ');
  for(const format of ['hwp','hwpx']){
   const bytes=format==='hwp'?seed.exportHwp():seed.exportHwpx();
   const original=Uint8Array.from(bytes),copied=createInstitutionTemplateCopy(wasm.HwpDocument,bytes,'몸말.'+format,{기관명:'행정과',안내:'보존'});
   const doc=new wasm.HwpDocument(copied);try{
    assert.equal(doc.getTextRange(0,0,0,doc.getParagraphLength(0,0)),'행정과 보존할 본문');
    assert.equal(JSON.parse(doc.getHeaderFooter(0,true,0)).text,'발신 행정과');
   }finally{doc.free();}
   // The current native writer moves the header control inside the surrogate pair.
   assert.throws(()=>createInstitutionTemplateCopy(wasm.HwpDocument,bytes,'몸말.'+format,{기관명:'행정😀과',안내:'보존'}),/머리말·꼬리말/);
   assert.deepEqual(bytes,original);
  }
  seed.splitParagraphInHeaderFooter(0,true,0,0,3);
  for(const format of ['hwp','hwpx']){
   const bytes=format==='hwp'?seed.exportHwp():seed.exportHwpx();
   assert.throws(()=>inspectInstitutionTemplate(wasm.HwpDocument,bytes,'복합.'+format),/머리말·꼬리말 항목/);
  }
 }finally{seed.free();}
});

test('a user-supplied template copies both formats, fills only marked body and table fields and preserves source styles',{
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!);
 const wasm=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await wasm.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const {HwpDocument}=wasm,doc=HwpDocument.createEmpty();
 try{
  doc.createBlankDocument();
  doc.insertText(0,0,0,'기관명 {{기관}}');
  doc.applyCharFormat(0,0,0,doc.getParagraphLength(0,0),JSON.stringify({fontSize:1400,bold:true}));
  doc.splitParagraph(0,0,doc.getParagraphLength(0,0));
  doc.insertText(0,1,0,'제출 요청 {{본문:요청 내용}}');
  doc.splitParagraph(0,1,doc.getParagraphLength(0,1));
  const table=JSON.parse(doc.createTable(0,2,0,1,2));
  doc.insertTextInCell(0,table.paraIdx,table.controlIdx,0,0,0,'담당');
  doc.insertTextInCell(0,table.paraIdx,table.controlIdx,1,0,0,'{{기관}}');
  for(const format of ['hwp','hwpx']){
   const source=format==='hwp'?doc.exportHwp():doc.exportHwpx();
   const path='official.'+format,original=new HwpDocument(source);
   const bytes=Uint8Array.from(source);
   try{
    assert.deepEqual(inspectInstitutionTemplate(HwpDocument,source,path),[{name:'기관',draft:false},{name:'요청 내용',draft:true}]);
    assert.throws(()=>createInstitutionTemplateCopy(HwpDocument,source,path,{기관:'시설과'}),/필수 입력/u);
    assert.throws(()=>createInstitutionTemplateCopy(HwpDocument,source,path,{기관:'{{중첩}}','요청 내용':'오늘 제출'}),/한 줄/u);
    const output=createInstitutionTemplateCopy(HwpDocument,source,path,{기관:'시설과','요청 내용':'오늘 자료를 제출합니다.'});
    assert.deepEqual(source,bytes);
    const reopened=new HwpDocument(output);
    try{
     assert.match(readHwpReferenceText(reopened),/기관명 시설과.*제출 요청 오늘 자료를 제출합니다/su);
     assert.match(readHwpReferenceText(original),/\{\{기관\}\}/u);
     assert.deepEqual(readStructure(reopened).tables[0].cells.map(cell=>cell.text),['담당','시설과']);
     assert.equal(JSON.parse(reopened.getCharPropertiesAt(0,0,0)).fontSize,1400);
     assert.deepEqual(JSON.parse(reopened.getPageDef(0)),JSON.parse(original.getPageDef(0)));
    }finally{reopened.free();}
   }finally{original.free();}
  }
 }finally{doc.free();}
});

test('institution copies preserve surrounding body and cell styles with repeated markers and Unicode values', {
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!),wasm=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await wasm.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const {HwpDocument}=wasm,seed=HwpDocument.createEmpty();
 try{
  seed.createBlankDocument();
  const text='🙂《{{기관}}》·{{기관}} 끝',first=2,last=10,fieldLength=6;
  seed.insertText(0,0,0,text);
  seed.applyCharFormat(0,0,first,first+fieldLength,'{"bold":true}');
  seed.applyCharFormat(0,0,last,last+fieldLength,'{"italic":true}');
  seed.splitParagraph(0,0,seed.getParagraphLength(0,0));
  const t=JSON.parse(seed.createTable(0,1,0,1,2)),c=t.controlIdx;
  seed.insertTextInCell(0,1,c,0,0,0,text);
  seed.applyCharFormatInCell(0,1,c,0,0,first,first+fieldLength,'{"bold":true}');
  seed.applyCharFormatInCell(0,1,c,0,0,last,last+fieldLength,'{"italic":true}');
  seed.insertTextInCell(0,1,c,1,0,0,'이웃');
  for(const format of ['hwp','hwpx']){
   const original=format==='hwp'?seed.exportHwp():seed.exportHwpx(),before=Uint8Array.from(original),name='기관.'+format;
   assert.deepEqual(inspectInstitutionTemplate(HwpDocument,original,name),[{name:'기관',draft:false}]);
   const bytes=createInstitutionTemplateCopy(HwpDocument,original,name,{기관:'행정😀지원과'});
   assert.deepEqual(original,before);
   const doc=new HwpDocument(bytes);
   try{
    const expected='🙂《행정😀지원과》·행정😀지원과 끝';
    assert.equal(doc.getTextRange(0,0,0,doc.getParagraphLength(0,0)),expected);
    assert.deepEqual(readStructure(doc).tables[0].cells.map(cell=>cell.text),[expected,'이웃']);
    for(const props of [(i:number)=>JSON.parse(doc.getCharPropertiesAt(0,0,i)),(i:number)=>JSON.parse(doc.getCellCharPropertiesAt(0,1,c,0,0,i))]){
     const characters=Array.from(expected),valueLength=Array.from('행정😀지원과').length;
     for(let i=0;i<characters.length;i++){
      const shape=props(i);
      assert.deepEqual([shape.bold,shape.italic],[i>=2&&i<2+valueLength,i>=4+valueLength&&i<4+2*valueLength],format+' offset '+i);
     }
    }
   }finally{doc.free();}
  }
  // The two halves of a single value have no unambiguous replacement style.
  seed.applyCharFormat(0,0,first+2,first+4,'{"italic":true}');
  const ambiguous=seed.exportHwpx();
  assert.throws(()=>inspectInstitutionTemplate(HwpDocument,ambiguous,'mixed.hwpx'),/같은 글자 모양/);
  assert.throws(()=>createInstitutionTemplateCopy(HwpDocument,ambiguous,'mixed.hwpx',{기관:'행정과'}),/같은 글자 모양/);
 }finally{seed.free();}
});

test('protected, named or structurally complex template cells cannot be filled and preserve original source bytes', {
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!),wasm=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await wasm.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 for(const kind of ['protected','named','protected-merge','protected-multiline']){
  const doc=wasm.HwpDocument.createEmpty();
  try{
   doc.createBlankDocument();doc.insertText(0,0,0,'일반 항목 {{기관}}');
   doc.splitParagraph(0,0,doc.getParagraphLength(0,0));doc.createTable(0,1,0,2,2);
   doc.insertTextInCell(0,1,0,0,0,0,'민원 {{담당}}');
   if(kind==='protected')doc.setCellProperties(0,1,0,0,'{"cellProtect":true}');
   if(kind==='named')doc.setCellProperties(0,1,0,0,'{"fieldName":"담당 필드"}');
   if(kind==='protected-merge'){doc.mergeTableCells(0,1,0,0,0,0,1);doc.setCellProperties(0,1,0,0,'{"cellProtect":true}');}
   if(kind==='protected-multiline'){doc.splitParagraphInCell(0,1,0,0,0,0);doc.setCellProperties(0,1,0,0,'{"cellProtect":true}');}
   for(const format of ['hwp','hwpx']){
    const original=format==='hwp'?doc.exportHwp():doc.exportHwpx(),before=Uint8Array.from(original),name='접수.'+format;
    assert.throws(()=>inspectInstitutionTemplate(wasm.HwpDocument,original,name),/표 셀|일반 본문/);
    assert.throws(()=>createInstitutionTemplateCopy(wasm.HwpDocument,original,name,{기관:'지원과',담당:'확인'}),/표 셀|일반 본문/);
    assert.deepEqual(original,before);
   }
  }finally{doc.free();}
 }
});

test('plain multi-paragraph form cells keep their paragraph and run formatting when repeated markers change length', {
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!),wasm=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await wasm.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const seed=wasm.HwpDocument.createEmpty();
 try{
  seed.createBlankDocument();const table=JSON.parse(seed.createTable(0,0,0,1,2)),container=[0,table.paraIdx,table.controlIdx] as const;
  const paragraphs=['수신 {{부서}}','서식 보존','요지 {{본문:내용}} · {{부서}}'];
  for(const [i,text] of paragraphs.entries()){
   if(i)seed.splitParagraphInCell(...container,0,i-1,seed.getCellParagraphLength(...container,0,i-1));
   seed.insertTextInCell(...container,0,i,0,text);
  }
  seed.applyCharFormatInCell(...container,0,1,0,2,'{"bold":true}');
  seed.applyCharFormatInCell(...container,0,2,3,12,'{"italic":true}');
  seed.applyParaFormatInCell(...container,0,2,'{"alignment":"right"}');seed.insertTextInCell(...container,1,0,0,'이웃 원문');
  for(const format of ['hwp','hwpx']){
   const original=format==='hwp'?seed.exportHwp():seed.exportHwpx(),copy=Uint8Array.from(original),name='검토.'+format;
   const result=createInstitutionTemplateCopy(wasm.HwpDocument,original,name,{부서:'행정😀지원과',내용:'자료 제출'});
   assert.deepEqual(original,copy);const reopened=new wasm.HwpDocument(result);
   try{
    assert.equal(reopened.getCellParagraphCount(...container,0),3);
    for(const [i,text] of ['수신 행정😀지원과','서식 보존','요지 자료 제출 · 행정😀지원과'].entries()){
     assert.equal(reopened.getTextInCell(...container,0,i,0,reopened.getCellParagraphLength(...container,0,i)),text);
    }
    assert.equal(JSON.parse(reopened.getCellCharPropertiesAt(...container,0,1,0)).bold,true);
    assert.equal(JSON.parse(reopened.getCellCharPropertiesAt(...container,0,2,3)).italic,true);
    assert.equal(JSON.parse(reopened.getCellParaPropertiesAt(...container,0,2)).alignment,'right');
    assert.equal(reopened.getTextInCell(...container,1,0,0,5),'이웃 원문');
   }finally{reopened.free();}
  }
 }finally{seed.free();}
});

test('official body and two marked paragraphs of a merged cell fill together across native save formats', {
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!),wasm=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await wasm.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const seed=wasm.HwpDocument.createEmpty();
 try{
  seed.createBlankDocument();seed.insertText(0,0,0,'기관 {{부서}}');
  seed.splitParagraph(0,0,seed.getParagraphLength(0,0));seed.createTable(0,1,0,3,3);
  const texts=['수신 {{부서}}','안건 {{본문:요지}}','{{날짜}}','1','2','3','4','5','6'];
  for(const [i,value] of texts.entries()){
   seed.insertTextInCell(0,1,0,i,0,0,value);
   seed.setCellProperties(0,1,0,i,'{"width":12000,"height":5000}');
  }
  seed.applyCharFormatInCell(0,1,0,1,0,3,Array.from(texts[1]).length,'{"bold":true}');
  seed.mergeTableCells(0,1,0,0,0,0,1);
  for(const format of ['hwp','hwpx']){
   const original=format==='hwp'?seed.exportHwp():seed.exportHwpx(),before=Uint8Array.from(original),name='공문.'+format;
   const fields=inspectInstitutionTemplate(wasm.HwpDocument,original,name);
   assert.deepEqual(fields,[{name:'부서',draft:false},{name:'요지',draft:true},{name:'날짜',draft:false}]);
   const output=createInstitutionTemplateCopy(wasm.HwpDocument,original,name,{부서:'지원과',요지:'자료 제출',날짜:'4월 7일'});
   assert.deepEqual(original,before);
   const doc=new wasm.HwpDocument(output);
   try{
    const cells=readStructure(doc).tables[0].cells;
    assert.equal(doc.getTextRange(0,0,0,doc.getParagraphLength(0,0)),'기관 지원과');
    assert.deepEqual(cells.map(c=>c.text),['수신 지원과\n안건 자료 제출','4월 7일','1','2','3','4','5','6']);
    assert.deepEqual([cells[0].rowSpan,cells[0].columnSpan],[1,2]);
    assert.equal(JSON.parse(doc.getCellCharPropertiesAt(0,1,0,0,1,0)).bold,false);
    assert.equal(JSON.parse(doc.getCellCharPropertiesAt(0,1,0,0,1,3)).bold,true);
   }finally{doc.free();}
  }
  seed.createHeaderFooter(0,true,0);seed.insertTextInHeaderFooter(0,true,0,0,0,'발신 {{부서}}');
  seed.applyCharFormatInHeaderFooter(0,true,0,0,0,0,9,'{"bold":true}');
  seed.createHeaderFooter(0,false,2);seed.insertTextInHeaderFooter(0,false,2,0,0,'회람 {{본문:요지}}');
  seed.createHeaderFooter(0,false,1);seed.insertTextInHeaderFooter(0,false,1,0,0,'짝수 쪽 원문');
  for(const format of ['hwp','hwpx']){
   const exportBytes=()=>format==='hwp'?seed.exportHwp():seed.exportHwpx();
   const original=exportBytes(),before=Uint8Array.from(original),name='복합.'+format;
   const output=createInstitutionTemplateCopy(wasm.HwpDocument,original,name,{부서:'지원과',요지:'검토 서류',날짜:'4월 7일'});
   assert.deepEqual(original,before);
   const doc=new wasm.HwpDocument(output);
   try{
    assert.equal(JSON.parse(doc.getHeaderFooter(0,true,0)).text,'발신 지원과');
    assert.equal(JSON.parse(doc.getCharPropertiesInHeaderFooter(0,true,0,0,0)).bold,true);
    assert.equal(JSON.parse(doc.getHeaderFooter(0,false,2)).text,'회람 검토 서류');
    assert.equal(JSON.parse(doc.getHeaderFooter(0,false,1)).text,'짝수 쪽 원문');
    assert.equal(readStructure(doc).tables[0].cells[0].text,'수신 지원과\n안건 검토 서류');
    assert.equal(JSON.parse(doc.getCellCharPropertiesAt(0,1,0,0,1,3)).bold,true);
   }finally{doc.free();}
  }
  seed.splitParagraphInHeaderFooter(0,false,1,0,3);
  for(const format of ['hwp','hwpx']){
   const original=format==='hwp'?seed.exportHwp():seed.exportHwpx(),before=Uint8Array.from(original);
   assert.throws(()=>createInstitutionTemplateCopy(wasm.HwpDocument,original,'복합.'+format,{부서:'지원과',요지:'서류',날짜:'4월 7일'}),/병합 표 셀/);
   assert.deepEqual(original,before);
  }
 }finally{seed.free();}
});
