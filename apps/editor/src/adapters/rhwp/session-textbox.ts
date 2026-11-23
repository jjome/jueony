import {sha256} from '@noble/hashes/sha2.js';
import {validateBodyCaret} from '../../modules/preferences/public/index.ts';
import type {BodyCaret} from '../../modules/preferences/public/index.ts';
import {validateTextBoxBookmark} from '../../modules/preferences/public/index.ts';
import type {TextBoxBookmark} from '../../modules/preferences/public/index.ts';
import {rootTextBoxBodyList} from './session-textbox-owner-capability-n014.ts';
export type TextBoxPosition={sectionIndex:number;paragraphIndex:number;charOffset:number;parentParaIndex?:number;controlIndex?:number;cellIndex?:number;cellParaIndex?:number;cellPath?:{controlIndex:number;cellIndex:number;cellParaIndex:number}[];isTextBox?:boolean};
type Position=TextBoxPosition;
type VisualCaret={pageIndex:number;x:number;y:number;height:number};
export type TextBoxSessionInput={getCursorPosition():Position;restoreSessionTextBox?(saved:TextBoxBookmark):boolean;cursor:{isInTextBox():boolean;isInHeaderFooter():boolean;isInFootnote():boolean;isInTableObjectSelection():boolean;isInPictureObjectSelection():boolean;hasSelection():boolean;getSelection():{anchor:Position;focus:Position}|null;getRect?():VisualCaret|null;};wasm:{requiresPasswordForSave?:boolean;borrowDocumentHandle?():any;}};
const integer=(v:unknown):v is number=>Number.isSafeInteger(v)&&(v as number)>=0&&(v as number)<=2147483647;
const instanceId=(v:unknown):v is number=>Number.isSafeInteger(v)&&(v as number)>0&&(v as number)<=4294967295;
// The native shape contract reports clockwise rotation in whole degrees.  A
// rotated textbox keeps the same story path, so it is safe to restore as long
// as the angle is explicit and is included in the story fingerprint below.
const rotationAngle=(v:unknown):v is number=>Number.isSafeInteger(v)&&(v as number)>=0&&(v as number)<360;
const json=(v:any):any=>typeof v==='string'?JSON.parse(v):v;
function normalized(v:any):any{if(Array.isArray(v))return v.map(normalized);if(v&&typeof v==='object')return Object.fromEntries(Object.keys(v).sort().filter(k=>!['charShapeId','paraShapeId','borderFillId'].includes(k)&&!(v.fillType==='none'&&['fillColor','patternColor','patternType'].includes(k))).map(k=>[k,normalized(v[k])]));return v;}
const hash=(v:any)=>Array.from(sha256(new TextEncoder().encode(JSON.stringify(normalized(v)))),n=>n.toString(16).padStart(2,'0')).join('');
const same=(a:any,b:any)=>JSON.stringify(normalized(a))===JSON.stringify(normalized(b));
function bookmark(section:number,paragraph:number,offset:number,text:string):BodyCaret|undefined{const chars=[...text];return validateBodyCaret({section,paragraph,offset,paragraphLength:chars.length,before:chars.slice(Math.max(0,offset-32),offset).join(''),after:chars.slice(offset,offset+32).join('')});}
export {bookmark as textBoxCaret,hash as textBoxFingerprint,same as sameTextBoxEvidence};
export function supportedTextBoxShape(p: any): boolean {
 return !!p && Object.hasOwn(p,'roundRate') && Number.isFinite(p.roundRate) && p.sizeProtect===false
  && p.tbVerticalAlignKnown===true && rotationAngle(p.rotationAngle) && typeof p.horzFlip==='boolean'
  && typeof p.vertFlip==='boolean' && ['none','solid'].includes(p.fillType)
  && ['tbMarginLeft','tbMarginRight','tbMarginTop','tbMarginBottom'].every(k=>integer(p[k]))
  && instanceId(p.instanceId) && instanceId(p.scInstId) && ['Top','Center','Bottom'].includes(p.tbVerticalAlign);
}
export function readRootTextBoxStory(wasm:TextBoxSessionInput['wasm'],section:number,parent:number,control:number){
 if(wasm.requiresPasswordForSave||![section,parent,control].every(integer))return;
 const d=wasm.borrowDocumentHandle?.()??wasm;
 if(section>=d.getSectionCount()||parent>=d.getParagraphCount(section))return;
 const flat=parent+Array.from({length:section},(_,s)=>d.getParagraphCount(s)).reduce((a:number,b:number)=>a+b,0),controls=json(d.getControls()),lists=json(d.getCursorModel()).lists;
 const hosts=controls.filter((c:any)=>c.list===0&&c.para===flat&&c.controlIndex===control);
 const hostControl=hosts[0],p=json(d.getShapeProperties(section,parent,control));
 const owned=lists.filter((l:any)=>l.hostListId===0&&l.sectionIndex===section&&l.hostPara===parent&&l.controlIndex===control);
 const body=rootTextBoxBodyList(owned,p.hasCaption);
 // A Rectangle advertises roundRate. Objects inside its text story need a deeper path.
 if(hosts.length!==1||hostControl.ctrlId!=='gso'||hostControl.props?.Lock!==0||!supportedTextBoxShape(p)||!body||body.paraCount>1024||controls.some((c:any)=>c.list===body.listId)||lists.some((l:any)=>l.hostListId===body.listId))return;
 const texts:string[]=[],paragraphs:any[]=[];let size=0,runsCount=0;
 if(d.getCellParagraphCount(section,parent,control,0)!==body.paraCount)return;
 for(let paragraph=0;paragraph<body.paraCount;paragraph++){
  const path=JSON.stringify([{controlIndex:control,cellIndex:0,cellParaIndex:paragraph}]),length=d.getCellParagraphLengthByPath(section,parent,path);if(!integer(length)||(size+=length)>100000)return;
  const text=d.getTextInCellByPath(section,parent,path,0,length);if(typeof text!=='string'||[...text].length!==length)return;
  const runs=json(d.getCharShapeRunsInCellByPath(section,parent,path,0,length));if(!Array.isArray(runs)||(runsCount+=runs.length)>4096||runs.some((r:any)=>!integer(r.startOffset)||!integer(r.endOffset)||r.startOffset>r.endOffset||r.endOffset>length))return;
  texts.push(text);paragraphs.push({paragraph:json(d.getCellParaPropertiesAt(section,parent,control,0,paragraph)),runs:runs.map((r:any)=>({start:r.startOffset,end:r.endOffset,characters:json(d.getCellCharPropertiesAtByPath(section,parent,path,r.startOffset))})),...(length===0?{emptyCharacters:json(d.getCellCharPropertiesAtByPath(section,parent,path,0))}:{})});
 }
 const hostLength=d.getParagraphLength(section,parent),hostText=d.getTextRange(section,parent,0,hostLength);if(!integer(hostLength)||hostLength>100000||typeof hostText!=='string'||[...hostText].length!==hostLength)return;
 function point(paragraph:number,offset:number){if(!integer(paragraph)||paragraph>=texts.length||!integer(offset)||offset>[...texts[paragraph]].length)return;const path=JSON.stringify([{controlIndex:control,cellIndex:0,cellParaIndex:paragraph}]),rect=json(d.getCursorRectByPath(section,parent,path,offset));if(!rect||!integer(rect.pageIndex)||!['x','y','height'].every(k=>Number.isFinite(rect[k]))||rect.height<=0)return;return bookmark(section,paragraph,offset,texts[paragraph]);}
 return {focus:{kind:'body' as const,caret:bookmark(section,parent,0,hostText)!},fingerprint:hash({section,parent,control,shape:p,hostControl:{ctrlId:hostControl.ctrlId,Lock:hostControl.props.Lock},hostText,texts,paragraphs}),
  contentFingerprint:()=>hash({texts,paragraphs}),point};
}
export function rootTextBoxPosition(p:Position):{section:number;parent:number;control:number;paragraph:number;offset:number}|undefined{
 const path=p.cellPath;if(p.isTextBox!==true||!integer(p.sectionIndex)||!integer(p.parentParaIndex)||!integer(p.controlIndex)||p.cellIndex!==0||!integer(p.cellParaIndex)||p.paragraphIndex!==p.cellParaIndex||!integer(p.charOffset)||path&&(path.length!==1||path[0].controlIndex!==p.controlIndex||path[0].cellIndex!==0||path[0].cellParaIndex!==p.cellParaIndex))return;
 return {section:p.sectionIndex,parent:p.parentParaIndex,control:p.controlIndex,paragraph:p.cellParaIndex,offset:p.charOffset};
}

function visualCaret(value:any):VisualCaret|undefined {
 if(!value||!integer(value.pageIndex)||!Number.isFinite(value.x)||!Number.isFinite(value.y)
  ||!Number.isFinite(value.height)||value.height<=0||value.cellOverflowed===true)return;
 return {pageIndex:value.pageIndex,x:value.x,y:value.y,height:value.height};
}
export function sameTextBoxVisualCaret(actual:VisualCaret|null|undefined,expected:VisualCaret|undefined):boolean {
 const a=visualCaret(actual);
 return !!a&&!!expected&&a.pageIndex===expected.pageIndex&&a.x===expected.x&&a.y===expected.y&&a.height===expected.height;
}

/** A soft wrap has two visual carets at one scalar boundary. Save no pixel coordinates. */
export function readRootTextBoxWrappedLineStart(wasm:TextBoxSessionInput['wasm'],position:Position):VisualCaret|undefined {
 const at=rootTextBoxPosition(position);
 if(!at||at.offset===0||wasm.requiresPasswordForSave)return;
 const {section,parent,control,paragraph,offset}=at;
 try {
  const doc=wasm.borrowDocumentHandle?.()??wasm;
  const next=json(doc.getLineInfoInCell(section,parent,control,0,paragraph,offset));
  if(!integer(next.lineIndex)||next.lineIndex===0||next.charStart!==offset||!integer(next.charEnd)||next.charEnd<=offset)return;
  const shape=json(doc.getShapeProperties(section,parent,control));
  if(!supportedTextBoxShape(shape)||shape.rotationAngle!==0||shape.horzFlip||shape.vertFlip||shape.hasCaption!==false)return;
  const path=JSON.stringify([{controlIndex:control,cellIndex:0,cellParaIndex:paragraph}]);
  const previous=json(doc.getLineInfoInCell(section,parent,control,0,paragraph,offset-1));
  if(!integer(previous.lineIndex)||next.lineIndex!==previous.lineIndex+1||previous.charEnd!==offset)return;
  const canonical=visualCaret(json(doc.getCursorRectByPath(section,parent,path,offset)));
  const previousEnd=visualCaret(json(doc.getCursorRectOnLine(section,paragraph,previous.lineIndex,true,parent,control,0,paragraph)));
  const nextStart=visualCaret(json(doc.getCursorRectOnLine(section,paragraph,next.lineIndex,false,parent,control,0,paragraph)));
  if(!sameTextBoxVisualCaret(canonical,previousEnd)||!previousEnd||!nextStart||previousEnd.pageIndex!==nextStart.pageIndex
   ||previousEnd.y>=nextStart.y)return;
  return nextStart;
 }catch{return;}
}
export function captureTextBoxCursor(input:TextBoxSessionInput|undefined):TextBoxBookmark|undefined{
 if(!input||!input.restoreSessionTextBox||!input.cursor.isInTextBox()||input.cursor.isInHeaderFooter()||input.cursor.isInFootnote()||input.cursor.isInTableObjectSelection()||input.cursor.isInPictureObjectSelection())return;
 try{const position=input.getCursorPosition(),at=rootTextBoxPosition(position);if(!at)return;const s=readRootTextBoxStory(input.wasm,at.section,at.parent,at.control),caret=s?.point(at.paragraph,at.offset);if(!s||!caret)return;
  const range=input.cursor.getSelection();let anchor:BodyCaret|undefined;
  if(range){const start=rootTextBoxPosition(range.anchor),end=rootTextBoxPosition(range.focus);if(!start||!end||!same(end,at)||!['section','parent','control'].every(k=>(start as any)[k]===(at as any)[k]))return;anchor=s.point(start.paragraph,start.offset);if(!anchor)return;}else if(input.cursor.hasSelection())return;
  const live=input.cursor.getRect?.();
  const wrappedStart=live&&readRootTextBoxWrappedLineStart(input.wasm,position);
  return validateTextBoxBookmark({kind:'textbox',focus:s.focus,control:at.control,caret,...(anchor?{anchor}:{}),
   ...(wrappedStart&&sameTextBoxVisualCaret(live,wrappedStart)?{focusAffinity:'wrapped-line-start'}:{}),storyFingerprint:s.fingerprint});
 }catch{return;}
}
export function restoreTextBoxCursor(input:TextBoxSessionInput|undefined,value:unknown):boolean{
 const saved=validateTextBoxBookmark(value);if(!input||!saved||!input.restoreSessionTextBox||input.cursor.isInHeaderFooter()||input.cursor.isInFootnote()||input.cursor.isInTableObjectSelection()||input.cursor.isInPictureObjectSelection())return false;
 try{const s=readRootTextBoxStory(input.wasm,saved.caret.section,saved.focus.caret.paragraph,saved.control);if(!s||s.fingerprint!==saved.storyFingerprint||!same(s.focus,saved.focus)||!same(s.point(saved.caret.paragraph,saved.caret.offset),saved.caret)||saved.anchor&&!same(s.point(saved.anchor.paragraph,saved.anchor.offset),saved.anchor))return false;return input.restoreSessionTextBox(saved);}catch{return false;}
}
