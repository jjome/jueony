import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {captureTextBoxCursor,restoreTextBoxCursor} from '../src/adapters/rhwp/session-textbox.ts';
import {restoreStudioTextBoxCursorN014} from '../src/adapters/rhwp/session-textbox-studio-restore-n014.ts';
import {validateTextBoxBookmark} from '../src/modules/preferences/public/index.ts';

const pkg=process.env.JUEONY_ENGINE_PACKAGE??fileURLToPath(new URL('../node_modules/@rhwp/core/',import.meta.url));
const {default:init,HwpDocument}=await import(pathToFileURL(resolve(pkg,'rhwp.js')).href);
await init({module_or_path:await readFile(resolve(pkg,'rhwp_bg.wasm'))});

type Position={sectionIndex:number;paragraphIndex:number;charOffset:number;parentParaIndex?:number;controlIndex?:number;cellIndex?:number;cellParaIndex?:number;cellPath?:any[];isTextBox?:boolean};
const clone=<T>(value:T):T=>structuredClone(value);
function cursor(initial:Position){
 let position=clone(initial),anchor:Position|undefined;
 const value:any={
  getPosition:()=>clone(position),moveTo:(next:Position)=>position=clone(next),setAnchor:()=>anchor??=clone(position),clearSelection:()=>anchor=undefined,
  getSelection:()=>anchor?{anchor:clone(anchor),focus:clone(position)}:null,hasSelection:()=>anchor!==undefined,
  exitHeaderFooterMode:()=>{},exitFootnoteMode:()=>{},exitCellSelectionMode:()=>{},exitBlockSelectionMode:()=>{},exitTableObjectSelection:()=>{},exitPictureObjectSelection:()=>{},resetPreferredX:()=>{},
 };
 return value;
}
function createRootTextBox(width=9000,height=4000,content='글상자'){
 const document=HwpDocument.createEmpty();document.createBlankDocument();document.splitParagraph(0,0,0);
 const created=JSON.parse(document.createShapeControl(JSON.stringify({sectionIdx:0,paraIdx:1,charOffset:0,width,height,treatAsChar:true,shapeType:'textbox'})));
 assert.equal(created.ok,true);document.insertTextInCell(0,1,created.controlIdx,0,0,0,content);return document;
}
const target=(offset:number):Position=>({sectionIndex:0,paragraphIndex:0,charOffset:offset,parentParaIndex:1,controlIndex:0,cellIndex:0,cellParaIndex:0,cellPath:[{controlIndex:0,cellIndex:0,cellParaIndex:0}],isTextBox:true});
function adapterInput(document:any,live:ReturnType<typeof cursor>){
 const wasm={borrowDocumentHandle:()=>document};
 return {wasm,getCursorPosition:()=>live.getPosition(),cursor:{
  isInTextBox:()=>true,isInHeaderFooter:()=>false,isInFootnote:()=>false,isInTableObjectSelection:()=>false,isInPictureObjectSelection:()=>false,
  hasSelection:()=>live.hasSelection(),getSelection:()=>live.getSelection(),getRect:()=>live.getRect?.()??null},
  restoreSessionTextBox:(saved:NonNullable<ReturnType<typeof validateTextBoxBookmark>>)=>restoreStudioTextBoxCursorN014({cursor:live,wasm},saved)};
}
function bookmark(document:any){
 const focus=target(3),anchor=target(0),captureCursor=cursor(anchor);captureCursor.setAnchor();captureCursor.moveTo(focus);
 const captured=captureTextBoxCursor(adapterInput(document,captureCursor));
 const properties=JSON.parse(document.getShapeProperties(0,1,0));
 if(properties.tbVerticalAlignKnown===true)assert.ok(captured,'patched engine must expose a capturable root textbox story');
 return captured??validateTextBoxBookmark({kind:'textbox',focus:{kind:'body',caret:{section:0,paragraph:1,offset:0,paragraphLength:0,before:'',after:''}},control:0,
  caret:{section:0,paragraph:0,offset:3,paragraphLength:3,before:'글상자',after:''},anchor:{section:0,paragraph:0,offset:0,paragraphLength:3,before:'',after:'글상자'},storyFingerprint:'a'.repeat(64)});
}
const bytes=(document:any,format:'hwp'|'hwpx'):Uint8Array=>format==='hwp'?document.exportHwp():document.exportHwpx();

test('Studio restores exact root textbox body range after HWP/HWPX reopen with or without a caption',()=>{
 const source=createRootTextBox();try{
  for(const hasCaption of [false,true])for(const format of ['hwp','hwpx'] as const){
   if(hasCaption) source.setShapeProperties(0,1,0,'{"hasCaption":true}');
   const reopened=new HwpDocument(bytes(source,format));try{
   const saved=bookmark(reopened);assert.ok(saved,format);
   const live=cursor({sectionIndex:0,paragraphIndex:0,charOffset:0}),before=bytes(reopened,format);
   if(JSON.parse(reopened.getShapeProperties(0,1,0)).tbVerticalAlignKnown===true)
    assert.equal(restoreTextBoxCursor(adapterInput(reopened,live),saved),true,format);
   assert.equal(restoreStudioTextBoxCursorN014({cursor:live,wasm:{borrowDocumentHandle:()=>reopened}},saved),true,format);
   assert.deepEqual(live.getPosition(),target(3));assert.deepEqual(live.getSelection(),{anchor:target(0),focus:target(3)});
   assert.deepEqual(bytes(reopened,format),before,`${format} callback is read-only`);
  }finally{reopened.free();}}
 }finally{source.free();}
});

test('caption creation invalidates an old body bookmark and Studio readback mismatch rolls back',()=>{
 const document=createRootTextBox();try{
  const saved=bookmark(document);assert.ok(saved);
  assert.equal(JSON.parse(document.setShapeProperties(0,1,0,JSON.stringify({hasCaption:true,captionText:'캡션'}))).ok,true);
  const untouched=cursor({sectionIndex:0,paragraphIndex:0,charOffset:0});
  assert.equal(restoreTextBoxCursor(adapterInput(document,untouched),saved),false);
  assert.deepEqual(untouched.getPosition(),{sectionIndex:0,paragraphIndex:0,charOffset:0});
 }finally{document.free();}
 const clean=createRootTextBox();try{
  const saved=bookmark(clean),broken=cursor({sectionIndex:0,paragraphIndex:0,charOffset:0});
  broken.getPosition=()=>({sectionIndex:0,paragraphIndex:0,charOffset:99});
  assert.equal(restoreStudioTextBoxCursorN014({cursor:broken,wasm:{borrowDocumentHandle:()=>clean}},saved),false);
 }finally{clean.free();}
});

test('wrapped textbox focus keeps the next line start at the same scalar after reopen',()=>{
 const source=createRootTextBox(6500,11000,'가😀나다라마바 사아자차카타파하 가갸거겨고교구규');
 try{
  for(const format of ['hwp','hwpx'] as const){
   const document=new HwpDocument(bytes(source,format)),reopened=new HwpDocument(bytes(document,format));
   try{
    assert.equal(JSON.parse(document.getLineInfoInCell(0,1,0,0,0,6)).charStart,6);
    const visual=JSON.parse(document.getCursorRectOnLine(0,0,1,false,1,0,0,0));
    const canonical=JSON.parse(document.getCursorRectByPath(0,1,JSON.stringify(target(6).cellPath),6));
    assert.notEqual(visual.y,canonical.y);
    const selection=cursor(target(13));selection.setAnchor();selection.moveTo(target(6));selection.getRect=()=>visual;
    const saved=captureTextBoxCursor(adapterInput(document,selection));
    assert.equal(saved?.focusAffinity,'wrapped-line-start');
    const verified=validateTextBoxBookmark(JSON.parse(JSON.stringify(saved)));
    assert.deepEqual(verified,saved);
    assert.equal(validateTextBoxBookmark({...saved,focusAffinity:'unverified'}),undefined);
    const body={sectionIndex:0,paragraphIndex:0,charOffset:0};
    const destination=cursor(body),unchanged=bytes(reopened,format);
    let displayed=canonical;
    destination.getRect=()=>displayed;
    destination.moveToLineStart=()=>{};
    assert.equal(restoreTextBoxCursor(adapterInput(reopened,destination),saved),false);
    assert.deepEqual(destination.getPosition(),body);
    assert.equal(destination.getSelection(),null);
    destination.moveToLineStart=()=>{displayed=JSON.parse(reopened.getCursorRectOnLine(0,0,1,false,1,0,0,0));};
    assert.equal(restoreTextBoxCursor(adapterInput(reopened,destination),saved),true);
    assert.deepEqual(destination.getSelection(),{anchor:target(13),focus:target(6)});
    assert.deepEqual(displayed,visual);

    // A real cursor move recomputes the canonical coordinates for its scalar.
    const move=destination.moveTo;
    destination.moveTo=(position:Position)=>{
     move(position);
     displayed=JSON.parse(reopened.getCursorRectByPath(0,1,JSON.stringify(position.cellPath),position.charOffset));
    };
    destination.clearSelection();destination.moveTo(target(17));destination.setAnchor();destination.moveTo(target(12));
    const oldVisual=JSON.parse(reopened.getCursorRectOnLine(0,0,2,false,1,0,0,0));
    displayed=oldVisual;
    let faultPending=false,faults=0;
    destination.moveToLineStart=()=>{
     const offset=destination.getPosition().charOffset;
     const {lineIndex}=JSON.parse(reopened.getLineInfoInCell(0,1,0,0,0,offset));
     displayed=JSON.parse(reopened.getCursorRectOnLine(0,0,lineIndex,false,1,0,0,0));
     if(offset===6&&faults===0)faultPending=true;
    };
    const controls=reopened.getControls.bind(reopened);
    reopened.getControls=()=>{
     if(faultPending){faultPending=false;faults++;throw Error('injected owner inventory failure after movement');}
     return controls();
    };
    try{
     assert.equal(restoreTextBoxCursor(adapterInput(reopened,destination),saved),false);
     assert.equal(faults,1);
     assert.deepEqual(destination.getSelection(),{anchor:target(17),focus:target(12)});
     assert.deepEqual(displayed,oldVisual);
     assert.equal(restoreTextBoxCursor(adapterInput(reopened,destination),saved),true);
     assert.deepEqual(displayed,visual);
    }finally{reopened.getControls=controls;}
    assert.deepEqual(bytes(reopened,format),unchanged);
   }finally{document.free();reopened.free();}
  }
 }finally{source.free();}
});

test('Studio patch delegates the browser callback to the fail-closed N014 adapter',async()=>{
 const source=await readFile(new URL('../scripts/integration/studio-patches.mjs',import.meta.url),'utf8');
 assert.match(source,/restoreStudioTextBoxCursorN014.*session-textbox-studio-restore-n014/u);
 assert.match(source,/if\(!restoreStudioTextBoxCursorN014\(\{cursor:this\.cursor,wasm:this\.wasm\},saved\)\)return false;/u);
 assert.doesNotMatch(source,/restoreSessionTextBox:[\s\S]{0,900}const point=/u);
});
