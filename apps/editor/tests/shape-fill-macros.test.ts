import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
import test from 'node:test';
import {describeVerifiedShapeFill,readShapeFillSources} from '../src/adapters/rhwp/agent-shape-fill.ts';
import {describeStructureChanges} from '../src/ui/agent-changes.ts';
import {executeDocumentOperations} from '../src/adapters/rhwp/execute.ts';
import {verifyPreservedExport} from '../src/adapters/rhwp/preservation.ts';
import {createAutomationFacade} from '../src/modules/automation/public/index.ts';
import type {Snapshot,EditOp} from '../src/modules/document/public/index.ts';
const digest=bytes=>createHash('sha256').update(bytes).digest('hex');

test('a saved solid shape recolor keeps its other properties and checks the destination in HWP and HWPX',{
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!);
 const wasm=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await wasm.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const {HwpDocument}=wasm,doc=HwpDocument.createEmpty(),automation=createAutomationFacade();
 try{
  doc.createBlankDocument();doc.insertText(0,0,0,'도형 옆 본문');
  for(const width of [6000,7000])doc.createShapeControl(JSON.stringify({sectionIdx:0,paraIdx:0,charOffset:0,shapeType:'rectangle',width,height:3500}));
  for(const format of ['hwp','hwpx'] as const){
   const exportBytes=target=>format==='hwp'?target.exportHwp():target.exportHwpx();
   const original=exportBytes(doc),live=new HwpDocument(original);
   try{
    const liveBytesBefore=digest(exportBytes(live));
    const current=():Snapshot=>({name:'shape.'+format,revision:'test',nodes:[],limitations:[],shapeFillSources:readShapeFillSources(live,true)});
    const before=current();
    const [[target,source],[other,unchanged]]=Object.entries(before.shapeFillSources!);
    const op:EditOp={kind:'set_shape_fill',target,color:'#336699',originalFingerprint:source.fingerprint};
    const template=automation.capture({message:'도형 색 변경',sourceIds:[],operations:[op]},before);
    assert.equal(template.version,4);
    assert.deepEqual(automation.shapes(template,before)?.map(item=>item.id),[target]);
    assert.throws(()=>automation.prepare(template,before,{}, {}, {}, other),/직접 선택/u);
    assert.throws(()=>automation.capture({message:'변경',sourceIds:[],operations:[{...op,originalFingerprint:'0'.repeat(64)}]},before),/확인/u);
    const generation=automation.prepare(template,before,{}, {}, {}, target);
    const snapshot=live.saveSnapshot();
    try{
     executeDocumentOperations(live,before,generation.operations);
     assert.equal(current().shapeFillSources![target].color,'#336699');
     assert.deepEqual(current().shapeFillSources![other],unchanged);
     const artifact=format==='hwp'?live.exportHwpWithReport():live.exportHwpxWithReport();
     try{
      const output=artifact.takeBytes();
      verifyPreservedExport(live,output,format,artifact.contentLoss(),bytes=>new HwpDocument(bytes));
      const reopened=new HwpDocument(output);
      try{
       assert.equal(readShapeFillSources(reopened,true)?.[target].color,'#336699');
       assert.equal(describeVerifiedShapeFill(reopened,before,{...op,color:'#123456'}),undefined);
       const shapeFill=describeVerifiedShapeFill(reopened,before,op);
       assert.deepEqual(shapeFill,{section:source.section,paragraph:source.paragraph,control:source.control,before:source.color,after:'#336699'});
       assert.deepEqual(describeStructureChanges({shapeFill}),[
        `${source.section+1}구역 ${source.paragraph+1}문단 도형 (개체 ${source.control+1}번) · 채우기 ${source.color} → #336699`,
       ]);
      }
      finally{reopened.free();}
     }finally{artifact.free();}
    }finally{live.restoreSnapshot(snapshot);live.discardSnapshot(snapshot);}
    assert.equal(digest(exportBytes(live)),liveBytesBefore);
   }finally{live.free();}
  }
 }finally{doc.free();}
});

test('multi-paragraph text box fill records include the inner story and preserve all text, styles and neighboring boxes', {
 skip:!process.env.JUEONY_ENGINE_PACKAGE&&'requires the restored Jueony engine',
},async()=>{
 const pkg=resolve(process.env.JUEONY_ENGINE_PACKAGE!),engine=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
 await engine.default({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});
 const automation=createAutomationFacade(),seed=engine.HwpDocument.createEmpty();
 try{
  seed.createBlankDocument();seed.insertText(0,0,0,'본문 원문');
  for(const p of [1,2]){
   seed.splitParagraph(0,p-1,seed.getParagraphLength(0,p-1));
   const box=JSON.parse(seed.createShapeControl(JSON.stringify({sectionIdx:0,paraIdx:p,charOffset:0,width:9000,height:4000,treatAsChar:true,shapeType:'textbox'})));
   seed.insertTextInCell(0,p,box.controlIdx,0,0,0,'기존 서식');
   seed.splitParagraphInCell(0,p,box.controlIdx,0,0,5);
   seed.insertTextInCell(0,p,box.controlIdx,0,1,0,p===1?'제목 내용':'다른 내용');
   seed.applyCharFormatInCell(0,p,box.controlIdx,0,1,0,2,'{"bold":true}');
  }
  for(const format of ['hwp','hwpx'] as const){
   const bytes=(doc:any)=>format==='hwp'?doc.exportHwp():doc.exportHwpx(),doc=new engine.HwpDocument(bytes(seed));
   try{
    const snapshot=():Snapshot=>({name:'글상자.'+format,revision:'record',nodes:[],limitations:[],shapeFillSources:readShapeFillSources(doc,true)});
    const base=snapshot(),shapes=Object.entries(base.shapeFillSources??{});
    assert.equal(shapes.length,2);
    const [[target,source],[neighbor,other]]=shapes;
    assert.equal(source.textBox,true);assert.notEqual(source.templateFingerprint,other.templateFingerprint);
    const op:EditOp={kind:'set_shape_fill',target,originalFingerprint:source.fingerprint,color:'#778899'};
    const template=automation.capture({message:'글상자 채우기',operations:[op],sourceIds:[]},base);
    assert.doesNotMatch(JSON.stringify(template),/기존 서식|제목 내용/);
    assert.throws(()=>automation.prepare(template,base,{},{},{},neighbor),/직접 선택/);
    const original=bytes(doc),undo=doc.saveSnapshot();
    try{
     doc.applyCharFormatInCell(0,source.paragraph,source.control,0,1,0,2,'{"italic":true}');
     const changed=snapshot();
     assert.throws(()=>automation.prepare(template,changed,{},{},{},target),/직접 선택/);
     assert.throws(()=>executeDocumentOperations(doc,base,[op]),/속성이 바뀌었습니다/);
     doc.restoreSnapshot(undo);
     executeDocumentOperations(doc,base,automation.prepare(template,base,{},{},{},target).operations);
     const artifact=format==='hwp'?doc.exportHwpWithReport():doc.exportHwpxWithReport();
     try{
      const output=artifact.takeBytes();verifyPreservedExport(doc,output,format,artifact.contentLoss(),b=>new engine.HwpDocument(b));
      const reopened=new engine.HwpDocument(output);
      try{
       const saved=readShapeFillSources(reopened,true)!;
       assert.equal(saved[target].color,'#778899');assert.deepEqual(saved[neighbor],other);
       assert.equal(reopened.getTextInCell(0,source.paragraph,source.control,0,1,0,5),'제목 내용');
       assert.equal(JSON.parse(reopened.getCellCharPropertiesAt(0,source.paragraph,source.control,0,1,0)).bold,true);
      }finally{reopened.free();}
     }finally{artifact.free();}
     doc.restoreSnapshot(undo);assert.deepEqual(bytes(doc),original);
    }finally{doc.discardSnapshot(undo);}
   }finally{doc.free();}
  }
 }finally{seed.free();}
});
