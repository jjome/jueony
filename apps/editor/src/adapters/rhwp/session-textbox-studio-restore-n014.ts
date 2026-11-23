import {validateCellTextBoxBookmark,validateTextBoxBookmark} from '../../modules/preferences/public/index.ts';
import type {TextBoxBookmark} from '../../modules/preferences/public/index.ts';
import {auditTextBoxOwnerCapabilityN014} from './session-textbox-owner-capability-n014.ts';
import {resolveCellTextBoxBookmark} from './session-cell-textbox.ts';
import {readRootTextBoxWrappedLineStart,sameTextBoxVisualCaret} from './session-textbox.ts';

type Position={sectionIndex:number;paragraphIndex:number;charOffset:number;parentParaIndex?:number;controlIndex?:number;cellIndex?:number;cellParaIndex?:number;cellPath?:{controlIndex:number;cellIndex:number;cellParaIndex:number}[];isTextBox?:boolean};

export type StudioTextBoxCursorPortN014={
 getPosition():Position;
 moveTo(position:Position):void;
 moveToLineStart?():void;
 getRect?():{pageIndex:number;x:number;y:number;height:number}|null;
 setAnchor():void;
 clearSelection():void;
 getSelection():{anchor:Position;focus:Position}|null;
 hasSelection():boolean;
 exitHeaderFooterMode():void;
 exitFootnoteMode():void;
 exitCellSelectionMode():void;
 exitBlockSelectionMode():void;
 exitTableObjectSelection():void;
 exitPictureObjectSelection():void;
 resetPreferredX():void;
};

export type StudioTextBoxRestoreInputN014={
 cursor:StudioTextBoxCursorPortN014;
 wasm:{requiresPasswordForSave?:boolean;borrowDocumentHandle?():unknown};
};

const callback={restoreSessionTextBox:()=>true};
function point(saved:TextBoxBookmark,caret:TextBoxBookmark['caret']):Position{
 return {sectionIndex:caret.section,paragraphIndex:caret.paragraph,charOffset:caret.offset,parentParaIndex:saved.focus.caret.paragraph,
  controlIndex:saved.control,cellIndex:0,cellParaIndex:caret.paragraph,
  cellPath:[{controlIndex:saved.control,cellIndex:0,cellParaIndex:caret.paragraph}],isTextBox:true};
}
function same(left:Position|undefined,right:Position):boolean{
 if(!left||left.sectionIndex!==right.sectionIndex||left.paragraphIndex!==right.paragraphIndex||left.charOffset!==right.charOffset
  ||left.parentParaIndex!==right.parentParaIndex||left.controlIndex!==right.controlIndex||left.cellIndex!==right.cellIndex
  ||left.cellParaIndex!==right.cellParaIndex||left.isTextBox!==true)return false;
 const a=left.cellPath,b=right.cellPath;
 return Array.isArray(a)&&Array.isArray(b)&&a.length===b.length&&a.every((entry,index)=>
  entry.controlIndex===b[index].controlIndex&&entry.cellIndex===b[index].cellIndex&&entry.cellParaIndex===b[index].cellParaIndex);
}
function capability(input:StudioTextBoxRestoreInputN014,target:Position){
 const document=(input.wasm.borrowDocumentHandle?.()??input.wasm) as any;
 const result=auditTextBoxOwnerCapabilityN014(document,callback,target);
 return result.complete&&result.capability.scope==='root-textbox'&&result.capability.restorationAddressable
  ?result.capability:undefined;
}
function resetModes(cursor:StudioTextBoxCursorPortN014){
 cursor.exitHeaderFooterMode();cursor.exitFootnoteMode();cursor.clearSelection();cursor.exitCellSelectionMode();cursor.exitBlockSelectionMode();
 cursor.exitTableObjectSelection();cursor.exitPictureObjectSelection();
}
function rollback(input:StudioTextBoxRestoreInputN014,position:Position,selection:{anchor:Position;focus:Position}|null,
 wrappedStart:ReturnType<typeof readRootTextBoxWrappedLineStart>){
 const {cursor,wasm}=input;
 try{
  resetModes(cursor);
  if(selection){cursor.moveTo(selection.anchor);cursor.setAnchor();cursor.moveTo(selection.focus);}
  else cursor.moveTo(position);
  cursor.resetPreferredX();
  if(!wrappedStart||!same(cursor.getPosition(),position)
   ||!sameTextBoxVisualCaret(readRootTextBoxWrappedLineStart(wasm,position),wrappedStart))return;
  try{
   cursor.moveToLineStart?.();
   if(same(cursor.getPosition(),position)&&sameTextBoxVisualCaret(cursor.getRect?.(),wrappedStart))return;
  }catch{/* Keep the logical rollback if the old visual layout cannot be reapplied. */}
  cursor.moveTo(position);cursor.resetPreferredX();
 }catch{/* Restoration failed closed; never report a successful text-box restore. */}
}

function restoreVerifiedSelection(
 input:StudioTextBoxRestoreInputN014,focus:Position,anchor:Position|undefined,verify:()=>boolean,adjustFocus?:()=>void,
):boolean{
 const {cursor,wasm}=input;
 const original=cursor.getPosition(),originalSelection=cursor.getSelection();
 const originalWrap=cursor.moveToLineStart&&cursor.getRect?readRootTextBoxWrappedLineStart(wasm,original):undefined;
 const originalVisual=originalWrap&&sameTextBoxVisualCaret(cursor.getRect?.(),originalWrap)?originalWrap:undefined;
 try{
  resetModes(cursor);
  if(anchor){cursor.moveTo(anchor);cursor.setAnchor();}
  cursor.moveTo(focus);cursor.resetPreferredX();
  adjustFocus?.();
  if(!same(cursor.getPosition(),focus))throw new Error('focus-readback');
  const selection=cursor.getSelection();
  if(anchor){if(!selection||!same(selection.anchor,anchor)||!same(selection.focus,focus))throw new Error('selection-readback');}
  else if(selection||cursor.hasSelection())throw new Error('unexpected-selection');
  if(!verify())throw new Error('owner-readback');
  return true;
 }catch{
  rollback(input,original,originalSelection,originalVisual);return false;
 }
}

/**
 * Studio-side cursor mutation for a previously validated TextBoxBookmark.
 *
 * Both endpoints must resolve to the same owner and addressable geometry.
 * The live selection and owner evidence are checked again after the move.
 */
export function restoreStudioTextBoxCursorN014(input:StudioTextBoxRestoreInputN014|undefined,value:unknown):boolean{
 if(!input)return false;
 const cellBookmark=validateCellTextBoxBookmark(value);
 if(cellBookmark){
  const target=resolveCellTextBoxBookmark(input.wasm,cellBookmark);
  return !!target&&restoreVerifiedSelection(input,target.focus,target.anchor,
   ()=>!!resolveCellTextBoxBookmark(input.wasm,cellBookmark));
 }
 const saved=validateTextBoxBookmark(value);
 if(!saved)return false;
 const focus=point(saved,saved.caret),anchor=saved.anchor?point(saved,saved.anchor):undefined;
 let focusCapability:ReturnType<typeof capability>,anchorCapability:ReturnType<typeof capability>;
 try{
  focusCapability=capability(input,focus);anchorCapability=anchor?capability(input,anchor):focusCapability;
  if(!focusCapability||!anchorCapability)return false;
  if(focusCapability.address.section!==anchorCapability.address.section||focusCapability.address.parentParagraph!==anchorCapability.address.parentParagraph
   ||focusCapability.address.path[0]?.controlIndex!==anchorCapability.address.path[0]?.controlIndex)return false;
 }catch{return false;}
 const wrappedStart=saved.focusAffinity?readRootTextBoxWrappedLineStart(input.wasm,focus):undefined;
 if(saved.focusAffinity&&(!wrappedStart||!input.cursor.moveToLineStart||!input.cursor.getRect))return false;
 return restoreVerifiedSelection(input,focus,anchor,()=>{
  const currentFocus=capability(input,focus),currentAnchor=anchor?capability(input,anchor):currentFocus;
  return !!currentFocus&&!!currentAnchor&&currentFocus.evidenceFingerprint===focusCapability?.evidenceFingerprint
   &&currentAnchor.evidenceFingerprint===anchorCapability?.evidenceFingerprint
   &&(!wrappedStart||sameTextBoxVisualCaret(input.cursor.getRect!(),wrappedStart)
    &&sameTextBoxVisualCaret(readRootTextBoxWrappedLineStart(input.wasm,focus),wrappedStart));
 },wrappedStart?()=>input.cursor.moveToLineStart!():undefined);
}
