import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import test from 'node:test';
import {pathToFileURL} from 'node:url';
import {executeDocumentOperations} from '../src/adapters/rhwp/execute.ts';
import {verifyPreservedExport} from '../src/adapters/rhwp/preservation.ts';
import {readStructure} from '../src/adapters/rhwp/structure.ts';
import {readTextBoxCharacterStyleSources} from '../src/adapters/rhwp/textbox-character-style.ts';
import {textBoxStoredCharacterStyleFixture,textBoxStyleBody} from '../scripts/lib/textbox-stored-character-style-fixture.mjs';
import {validateEditOperations,type Snapshot} from '../src/modules/document/public/index.ts';
import {captureTemplate,createAutomationFacade} from '../src/modules/automation/public/index.ts';

test('Agent applies an exact stored character-style range and preserves its link on both formats',{
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!);
 const wasm=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await wasm.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const doc=wasm.HwpDocument.createEmpty();
 const text='가😀나다라';
 try{
  doc.createBlankDocument();
  doc.insertText(0,0,0,text);
  doc.splitParagraph(0,0,Array.from(text).length);
  doc.insertText(0,1,0,'표본');
  doc.applyCharFormat(0,1,0,2,JSON.stringify({bold:true,fontSize:1800,textColor:'#225588'}));
  const shape=JSON.parse(doc.getCharPropertiesAt(0,1,0)).charShapeId;
  const styleId=doc.createStyle(JSON.stringify({name:'업무 강조',englishName:'WorkEmphasis',type:1,nextStyleId:0,baseCharShapeId:shape}));
  doc.deleteParagraph(0,1);
  for(const format of ['hwp','hwpx']){
    const encode=(native:any)=>format==='hwpx'?native.exportHwpx():native.exportHwp();
    const current=new wasm.HwpDocument(encode(doc));
    try{
      const base:Snapshot={revision:'r1',name:'style.'+format,limitations:[],nodes:[{section:0,paragraph:0,id:'s0p0',text,editable:true}],structure:readStructure(current)};
      assert(base.structure!.storedCharacterStyles?.[styleId]);
      const properties={storedStyle:{styleId,start:1,count:2,originalText:'😀나'}};
      const op={kind:'format_characters',target:'s0p0',properties};
      for(const rejected of [{...op,properties:{...properties,bold:true}},
        {...op,properties:{storedStyle:{...properties.storedStyle,originalText:'가나'}}}]){
        assert.throws(()=>validateEditOperations([rejected],base),/글자 스타일|원문/);
      }
      assert.throws(()=>captureTemplate({message:'스타일',sourceIds:[],operations:validateEditOperations([op],base)},base),/다른 문서의 반복 작업/);
      const before=encode(current),undo=current.saveSnapshot();
      try{
        executeDocumentOperations(current,base,validateEditOperations([op],base));
        const artifact=format==='hwpx'?current.exportHwpxWithReport():current.exportHwpWithReport();
        try{
          const bytes=artifact.takeBytes();
          verifyPreservedExport(current,bytes,format,artifact.contentLoss(),bytes=>new wasm.HwpDocument(bytes));
          const reopened=new wasm.HwpDocument(bytes);
          try{
            const stored=JSON.parse(reopened.getStyleList()).find((value:any)=>value.id===styleId);
            assert.equal(reopened.getTextRange(0,0,0,5),text);
            const shapes=Array.from({length:5},(_,offset)=>JSON.parse(reopened.getCharPropertiesAt(0,0,offset)).charShapeId);
            assert.deepEqual(shapes.map(id=>id===stored.charShapeId),[false,true,true,false,false]);
          }finally{reopened.free();}
        }finally{artifact.free();}
        current.restoreSnapshot(undo);
        assert.deepEqual(encode(current),before);
        current.updateStyle(styleId,JSON.stringify({name:'변경한 정의',type:1,nextStyleId:0}));
        const stale=encode(current);
        assert.throws(()=>executeDocumentOperations(current,base,validateEditOperations([op],base)),/정의가 바뀌었습니다/);
        assert.deepEqual(encode(current),stale);
      }finally{current.discardSnapshot(undo);}
    }finally{current.free();}
  }
 }finally{doc.free();}
});

test('Agent stored style applies only to a witnessed root text box range with one paragraph',{
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!),wasm=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await wasm.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 for(const format of ['hwp','hwpx']){
  const {bytes,controls,styleId,word}=textBoxStoredCharacterStyleFixture(wasm.HwpDocument,format);
  const doc=new wasm.HwpDocument(bytes),encode=()=>format==='hwp'?doc.exportHwp():doc.exportHwpx();
  try{
   const [control,neighbor]=controls,target=`s0p1o${control}`,neighborId=`s0p1o${neighbor}`;
   const sources=readTextBoxCharacterStyleSources(doc)!;
   assert.notEqual(sources[target].fingerprint,sources[neighborId].fingerprint);
   assert.equal(sources[target].textFingerprint,sources[neighborId].textFingerprint);
   const base:Snapshot={revision:'text-box',name:'style.'+format,limitations:[],nodes:[],structure:readStructure(doc),textBoxCharacterStyleSources:sources};
   const op={kind:'apply_textbox_character_style',target,originalFingerprint:sources[target].fingerprint,
    storedStyle:{styleId,start:1,count:2,originalText:'😀나'}};
   const original=encode(),undo=doc.saveSnapshot();
   try{
    for(const invalid of [{...op,target:neighborId},{...op,originalFingerprint:'0'.repeat(64)},
       {...op,storedStyle:{...op.storedStyle,start:4}},{...op,storedStyle:{...op.storedStyle,styleId:255}}]){
     assert.throws(()=>validateEditOperations([invalid],base),/글상자|스타일/u);
    }
    assert.throws(()=>validateEditOperations([op,op],base),/단독/u);
    assert.throws(()=>executeDocumentOperations(doc,base,validateEditOperations([
     {...op,storedStyle:{...op.storedStyle,originalText:'가나'}},
    ],base)),/원래 문자/u);
    assert.deepEqual(encode(),original);
    const fullStyles=doc.getStyleList(),bodyStyle=doc.getCharPropertiesAt(0,0,0);
    const shape=doc.getShapeProperties(0,1,control),paragraph=doc.getCellParaPropertiesAt(0,1,control,0,0);
    executeDocumentOperations(doc,base,validateEditOperations([op],base));
    const saved=encode(),redo=doc.saveSnapshot();
    const reopened=new wasm.HwpDocument(saved);
    try{
     const style=JSON.parse(fullStyles).find((item:any)=>item.id===styleId).charShapeId;
     for(const current of [doc,reopened]){
      assert.equal(current.getStyleList(),fullStyles);
      assert.equal(current.getCharPropertiesAt(0,0,0),bodyStyle);
      assert.equal(current.getTextRange(0,0,0,Array.from(textBoxStyleBody).length),textBoxStyleBody);
      assert.equal(current.getShapeProperties(0,1,control),shape);
      assert.equal(current.getCellParaPropertiesAt(0,1,control,0,0),paragraph);
      for(const box of controls)assert.equal(current.getTextInCell(0,1,box,0,0,0,Array.from(word).length),word);
      const styled=(box:number)=>Array.from(word,(_,offset)=>JSON.parse(current.getCellCharPropertiesAt(0,1,box,0,0,offset)).charShapeId===style);
      assert.deepEqual(styled(control),[false,true,true,false,false]);
      assert.deepEqual(styled(neighbor),[false,false,false,false,false]);
     }
     doc.restoreSnapshot(undo);assert.deepEqual(encode(),original);
     doc.restoreSnapshot(redo);assert.deepEqual(encode(),saved);
    }finally{reopened.free();doc.discardSnapshot(redo);}
    doc.restoreSnapshot(undo);
    assert.equal(JSON.parse(doc.splitParagraphInCell(0,1,control,0,0,3)).ok,true);
    assert.equal(readTextBoxCharacterStyleSources(doc)?.[target],undefined);
    assert.ok(readTextBoxCharacterStyleSources(doc)?.[neighborId]);
    const multi=encode();
    assert.throws(()=>executeDocumentOperations(doc,base,validateEditOperations([op],base)),/글상자/u);
    assert.deepEqual(encode(),multi);
   }finally{doc.discardSnapshot(undo);}
  }finally{doc.free();}
 }
});

test('recorded text box style binds only a different matching instance and rechecks the stored definition',{
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!),wasm=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await wasm.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const automation=createAutomationFacade();
 for(const format of ['hwp','hwpx']){
  const {bytes,controls,styleId,word}=textBoxStoredCharacterStyleFixture(wasm.HwpDocument,format);
  const doc=new wasm.HwpDocument(bytes),encode=()=>format==='hwp'?doc.exportHwp():doc.exportHwpx();
  try{
   const [original,destination]=controls,first=`s0p1o${original}`,other=`s0p1o${destination}`;
   const current=():Snapshot=>({revision:'macro',name:'style.'+format,limitations:[],nodes:[],
     structure:readStructure(doc),textBoxCharacterStyleSources:readTextBoxCharacterStyleSources(doc)});
   const before=current(),sources=before.textBoxCharacterStyleSources!;
   assert.equal(sources[first].templateFingerprint,sources[other].templateFingerprint);
   assert.notEqual(sources[first].instanceFingerprint,sources[other].instanceFingerprint);
   const storedStyle={styleId,start:1,count:2,originalText:'😀나'};
   const op={kind:'apply_textbox_character_style' as const,target:first,originalFingerprint:sources[first].fingerprint,storedStyle};
   const template=automation.capture({message:'스타일',sourceIds:[],operations:[op]},before);
   assert.equal(template.version,5);
   assert.deepEqual(template.operations,[{kind:op.kind,storedStyle}]);
   assert(!JSON.stringify(template).includes(word));
   assert.deepEqual(automation.shapes(template,before)?.map(item=>item.id),[other]);
   assert.throws(()=>automation.prepare(template,before,{},{},{}),/직접 선택/u);
   assert.throws(()=>automation.prepare(template,before,{},{},{},first),/다른 글상자/u);
   assert.throws(()=>automation.prepare(template,before,{unexpected:'입력'},{},{},other),/직접 고른/u);
   const forged=structuredClone(template);
   Object.assign(forged.operations[0],{target:first,originalFingerprint:sources[first].fingerprint});
   assert.throws(()=>automation.validate(forged),/원본 정보/u);
   const replay=automation.prepare(template,before,{},{},{},other);
   assert.deepEqual(replay.operations,[{...op,target:other,originalFingerprint:sources[other].fingerprint}]);
   const base=encode(),undo=doc.saveSnapshot();
   try{
    assert.equal(JSON.parse(doc.applyCharFormatInCell(0,1,destination,0,0,0,1,'{"bold":true}')).ok,true);
    const changedFormat=current();
    assert.equal(changedFormat.textBoxCharacterStyleSources![other].textFingerprint,sources[other].textFingerprint);
    assert.deepEqual(automation.shapes(template,changedFormat),[]);
    assert.throws(()=>executeDocumentOperations(doc,before,replay.operations),/서식이 바뀌었습니다/u);
    doc.restoreSnapshot(undo);
    doc.deleteTextInCell(0,1,destination,0,0,0,1);
    doc.insertTextInCell(0,1,destination,0,0,0,'카');
    assert.deepEqual(automation.shapes(template,current()),[]);
    doc.restoreSnapshot(undo);
    doc.updateStyleShapes(styleId,'{"italic":true,"textColor":"#884422"}','{}');
    assert.deepEqual(automation.shapes(template,current()),[]);
    assert.throws(()=>executeDocumentOperations(doc,before,replay.operations),/정의가 바뀌었습니다/u);
    doc.restoreSnapshot(undo);
    executeDocumentOperations(doc,before,replay.operations);
    assert.deepEqual(automation.shapes(template,current()),[]);
    const saved=encode(),reopened=new wasm.HwpDocument(saved);
    try{
     assert.equal(reopened.getStyleList(),doc.getStyleList());
     assert.equal(readTextBoxCharacterStyleSources(reopened)![first].templateFingerprint,sources[first].templateFingerprint);
     const style=before.structure!.storedCharacterStyles![styleId].charShapeId;
     const selected=Array.from(word,(_,offset)=>JSON.parse(reopened.getCellCharPropertiesAt(0,1,destination,0,0,offset)).charShapeId===style);
     assert.deepEqual(selected,[false,true,true,false,false]);
    }finally{reopened.free();}
    doc.restoreSnapshot(undo);assert.deepEqual(encode(),base);
   }finally{doc.discardSnapshot(undo);}
  }finally{doc.free();}
 }
});
