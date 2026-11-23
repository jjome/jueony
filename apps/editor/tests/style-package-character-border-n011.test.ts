import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {exportStylePackage,importStylePackage,preflightStylePackage} from '../src/adapters/rhwp/style-package-native.ts';
import {readOwnedZip,writeOwnedZip} from '../scripts/lib/owned-zip.mjs';

const packageRoot=process.env.JUEONY_ENGINE_PACKAGE;

async function engine(){
  if(!packageRoot)throw new Error('JUEONY_ENGINE_PACKAGE is required');
  const root=resolve(packageRoot),module:any=await import(pathToFileURL(resolve(root,'rhwp.js')).href+`?n011=${Date.now()}`);
  await module.default({module_or_path:await readFile(resolve(root,'rhwp_bg.wasm'))});
  return module.HwpDocument;
}

const simpleDecoration={
  borderLeft:{type:1,width:5,color:'#123456'},borderRight:{type:0,width:0,color:'#000000'},
  borderTop:{type:1,width:3,color:'#654321'},borderBottom:{type:1,width:5,color:'#123456'},
  fillType:'solid',fillColor:'#abcdef',patternColor:'#000000',patternType:-1,
};

function createCharacterStyle(document:any,name:string,decoration:any){
  const inserted=JSON.parse(document.insertParagraph(0,document.getParagraphCount(0)-1)),paragraph=inserted.paraIdx;
  assert.equal(inserted.ok,true);assert.equal(JSON.parse(document.insertText(0,paragraph,0,'가')).ok,true);
  assert.equal(JSON.parse(document.applyCharFormat(0,paragraph,0,1,JSON.stringify(decoration))).ok,true);
  const charShapeId=JSON.parse(document.getCharPropertiesAt(0,paragraph,0)).charShapeId;
  const id=document.createStyle(JSON.stringify({name,englishName:name+'English',type:1,nextStyleId:0,baseCharShapeId:charShapeId}));
  assert.equal(JSON.parse(document.deleteParagraph(0,paragraph)).ok,true);
  return id;
}

test('simple character BorderFill imports through a real CharShape resource and survives HWP/HWPX', {skip:!packageRoot}, async()=>{
  const HwpDocument=await engine(),source=HwpDocument.createEmpty(),target=HwpDocument.createEmpty();source.createBlankDocument();target.createBlankDocument();
  try{
    const styleId=createCharacterStyle(source,'문자 테두리',simpleDecoration),beforeHwp=source.exportHwp(),beforeHwpx=source.exportHwpx();
    const value=exportStylePackage(source,[styleId]);
    assert.deepEqual(value.styles.map(({type,next})=>[type,next]),[[1,0]]);
    assert.deepEqual(value.styles[0].char.decoration,simpleDecoration);
    assert.deepEqual(source.exportHwp(),beforeHwp);assert.deepEqual(source.exportHwpx(),beforeHwpx);
    target.insertText(0,0,0,'기존 본문');const targetText=target.getTextFileUnicode(),ids=importStylePackage(target,value);
    assert.equal(target.getTextFileUnicode(),targetText);
    for(const method of ['exportHwp','exportHwpx']){
      const reopened=new HwpDocument(target[method]());
      try{
        const detail=JSON.parse(reopened.getStyleDetail(ids[0])).charProps;
        for(const key of ['borderLeft','borderRight','borderTop','borderBottom'])assert.deepEqual(detail[key],simpleDecoration[key],method+':'+key);
        assert.equal(detail.fillType,'solid',method);assert.equal(detail.fillColor,'#abcdef',method);assert.equal(detail.patternType,-1,method);
        assert.equal(reopened.getTextFileUnicode(),targetText,method);
      }finally{reopened.free();}
    }
  }finally{source.free();target.free();}
});

test('an unrelated advanced paragraph style cannot block the selected character style export', {skip:!packageRoot}, async()=>{
  const HwpDocument=await engine(),seed=HwpDocument.createEmpty();seed.createBlankDocument();
  try{
    const id=createCharacterStyle(seed,'개별 강조',simpleDecoration),paragraph=JSON.parse(seed.insertParagraph(0,0)).paraIdx;
    const borderLeft={type:2,width:5,color:'#123456'};
    assert.equal(JSON.parse(seed.applyParaFormat(0,paragraph,JSON.stringify({borderLeft}))).ok,true);
    const paraShapeId=JSON.parse(seed.getParaPropertiesAt(0,paragraph)).paraShapeId;
    assert.equal(JSON.parse(seed.deleteParagraph(0,paragraph)).ok,true);
    const parts=readOwnedZip(seed.exportHwpx()),header=parts.find(([name])=>name==='Contents/header.xml')!;
    const original=String(header[1]),updated=original.replace(/(<hh:style\b[^>]*\bid="0"[^>]*\bparaPrIDRef=")\d+("[^>]*>)/u,(_,prefix,suffix)=>`${prefix}${paraShapeId}${suffix}`);
    assert.notEqual(updated,original);
    header[1]=Buffer.from(updated);
    const prepared=new HwpDocument(writeOwnedZip(parts));
    try{
      for(const method of ['exportHwp','exportHwpx']){
        const source=new HwpDocument(prepared[method]());
        try{
          const before=source[method]();
          assert.deepEqual(JSON.parse(source.getStoredStyleDetail(0)).paraProps.borderLeft,borderLeft);
          assert.deepEqual(exportStylePackage(source,[id]).styles.map(({name,type,next})=>[name,type,next]),[['개별 강조',1,0]]);
          assert.throws(()=>exportStylePackage(source,[id,0]),/고급 효과/u);
          assert.deepEqual(source[method](),before);
        }finally{source.free();}
      }
    }finally{prepared.free();}
  }finally{seed.free();}
});

test('advanced character borders refuse and the default ten-level outline and numbering definition export exactly', {skip:!packageRoot}, async()=>{
  const HwpDocument=await engine(),document=HwpDocument.createEmpty();document.createBlankDocument();
  try{
    const advanced=createCharacterStyle(document,'고급 문자 테두리',{...simpleDecoration,borderLeft:{type:2,width:5,color:'#123456'}}),before=document.exportHwpx();
    assert.throws(()=>exportStylePackage(document,[advanced]),/고급 테두리·무늬·그라데이션/);
    assert.deepEqual(document.exportHwpx(),before);
    const numberingDefinitions=JSON.parse(document.getAgentNumberingDefinitions());
    assert.equal(numberingDefinitions.find((item:any)=>item.id===1)?.editable,false);
    assert.deepEqual(JSON.parse(document.getAgentOutlineDefinition(0)),{definitionId:1});
    const definition=JSON.parse(document.getPortableStyleNumbering(1));
    assert.equal(definition.levels.length,10);
    assert.deepEqual(exportStylePackage(document,[2]).styles[0].para.outline,{level:0,definition});
    document.insertParagraph(0,0);assert.equal(JSON.parse(document.applyParaFormat(0,1,JSON.stringify({headType:'Number',numberingId:1,paraLevel:0}))).ok,true);
    const paraShapeId=JSON.parse(document.getParaPropertiesAt(0,1)).paraShapeId,numbered=document.createStyle(JSON.stringify({name:'번호 스타일',englishName:'Numbered',type:0,nextStyleId:0,baseParaShapeId:paraShapeId}));
    document.deleteParagraph(0,1);const numberedBefore=document.exportHwpx();
    assert.deepEqual(exportStylePackage(document,[numbered]).styles[0].para.numbering,{level:0,definition});
    assert.deepEqual(document.exportHwpx(),numberedBefore);
  }finally{document.free();}
});

test('malformed portable character BorderFill fails before target mutation', {skip:!packageRoot}, async()=>{
  const HwpDocument=await engine(),source=HwpDocument.createEmpty(),target=HwpDocument.createEmpty();source.createBlankDocument();target.createBlankDocument();
  try{
    const id=createCharacterStyle(source,'검증 문자 테두리',simpleDecoration),value:any=exportStylePackage(source,[id]);
    const update=target.updateStyleShapes.bind(target),rollbackHwp=target.exportHwp(),rollbackHwpx=target.exportHwpx();target.updateStyleShapes=()=>false;
    try{assert.throws(()=>importStylePackage(target,value),/모양 또는 다음 스타일/);}finally{target.updateStyleShapes=update;}
    assert.deepEqual(target.exportHwp(),rollbackHwp);assert.deepEqual(target.exportHwpx(),rollbackHwpx);
    value.styles[0].char.decoration.borderLeft.type=2;
    const beforeHwp=target.exportHwp(),beforeHwpx=target.exportHwpx(),beforeStyles=target.getStyleList();
    assert.throws(()=>importStylePackage(target,value),/허용 범위|기본 없음 또는 실선/);
    assert.deepEqual(target.exportHwp(),beforeHwp);assert.deepEqual(target.exportHwpx(),beforeHwpx);assert.equal(target.getStyleList(),beforeStyles);
  }finally{source.free();target.free();}
});

test('character-only imports preserve a receiving default style with a nonportable paragraph border', {skip:!packageRoot}, async()=>{
 const HwpDocument=await engine(),origin=HwpDocument.createEmpty(),seed=HwpDocument.createEmpty();
 origin.createBlankDocument();seed.createBlankDocument();
 const check=(value:string)=>assert.equal(JSON.parse(value).ok,true);
 const advanced={type:2,width:5,color:'#123456'};
 const methods=['exportHwp','exportHwpx'] as const;
 try{
  const id=createCharacterStyle(origin,'가져올 글자 강조',{bold:true,textColor:'#225588'});
  check(seed.insertText(0,0,0,'기존 수신 문단'));
  check(seed.applyParaFormat(0,0,JSON.stringify({borderLeft:advanced})));
  const paraShapeId=JSON.parse(seed.getParaPropertiesAt(0,0)).paraShapeId;
  const parts=readOwnedZip(seed.exportHwpx()),header=parts.find(([name])=>name==='Contents/header.xml')!;
  const xml=header[1].toString('utf8'),updated=xml.replace(/(<hh:style\b[^>]*\bid="0"[^>]*\bparaPrIDRef=")\d+("[^>]*>)/u,
   (_,left,right)=>left+paraShapeId+right);
  assert.notEqual(xml,updated);header[1]=Buffer.from(updated);
  const prepared=new HwpDocument(writeOwnedZip(parts));
  try{
   for(const sourceMethod of methods){
    const source=new HwpDocument(origin[sourceMethod]());
    try{
     const value=exportStylePackage(source,[id]),mixed=exportStylePackage(source,[id,0]);
     for(const method of methods){
      const doc=new HwpDocument(prepared[method]());
      try{
       const before=doc[method](),styleBefore=doc.getStoredStyleDetail(0),paraBefore=doc.getParaPropertiesAt(0,0);
       const text=doc.getTextFileUnicode(),context={fileName:method==='exportHwp'?'target.hwp':'target.hwpx',
        borrowDocumentHandle:()=>doc,getWasmModuleExports:()=>({HwpDocument})};
       assert.deepEqual(JSON.parse(styleBefore).paraProps.borderLeft,advanced);
       assert.throws(()=>preflightStylePackage(context,mixed),/원본 참조에 고급 효과/u);
       assert.throws(()=>importStylePackage(doc,mixed),/원본 참조에 고급 효과/u);
       preflightStylePackage(context,value);
       assert.deepEqual(doc[method](),before);
       const undo=doc.saveSnapshot();
       try{
        const [styleId]=importStylePackage(doc,value);
        const saved=doc[method](),copy=new HwpDocument(saved);
        try{
         assert.equal(copy.getStoredStyleDetail(0),styleBefore);
         assert.equal(copy.getParaPropertiesAt(0,0),paraBefore);
         const imported=JSON.parse(copy.getStyleList())[styleId];
         assert.equal(imported.paraShapeId,0);assert.notEqual(imported.paraShapeId,paraShapeId);
         check(copy.applyStyle(0,0,styleId));
         assert.equal(copy.getParaPropertiesAt(0,0),paraBefore);
         assert.equal(copy.getTextFileUnicode(),text);
         assert.equal(JSON.parse(copy.getCharPropertiesAt(0,0,0)).bold,true);
         doc.restoreSnapshot(undo);assert.deepEqual(doc[method](),before);
        }finally{copy.free();}
       }finally{doc.discardSnapshot(undo);}
      }finally{doc.free();}
     }
    }finally{source.free();}
   }
  }finally{prepared.free();}
 }finally{origin.free();seed.free();}
});
