import type {ReferenceChangeReview} from '../modules/agent/public/index.ts';
import {sectionChangeReceipt} from '../modules/document/public/index.ts';
import {describeStructureChanges,describeTableLocation} from './agent-changes.ts';
import {describeReferenceOperation} from './reference-change-details.ts';
import {element as $} from './dom.ts';

export function describeVerifiedTableTopology({before,after}:NonNullable<ReferenceChangeReview['verifiedTableTopology']>):string[]{
 const describe=(table:typeof before[number])=>`${describeTableLocation(table)} · ${table.rows}행 × ${table.columns}열`;
 const range=(start:number,end:number)=>`${start===end?start:`${start}~${end}`}행`;
 const count=`작업 대상 표 수 ${before.length}개 → ${after.length}개`;
 if(before.length===1&&after.length===2){
  return [count,`변경 전 · ${describe(before[0])}`,
   `변경 후 · ${describe(after[0])} · 원래 ${range(1,after[0].rows)}`,
   `변경 후 · ${describe(after[1])} · 원래 ${range(after[0].rows+1,before[0].rows)}`];
 }
 return [count,`변경 전 · ${describe(before[0])} · 붙인 뒤 ${range(1,before[0].rows)}`,
  `변경 전 · ${describe(before[1])} · 붙인 뒤 ${range(before[0].rows+1,after[0].rows)}`,
  `변경 후 · ${describe(after[0])}`];
}

export function reviewReferenceChanges(review:ReferenceChangeReview,signal:AbortSignal):Promise<boolean>{
 const dialog=$<HTMLDialogElement>('reference-change-review');
 if(signal.aborted||dialog.open)return Promise.resolve(false);
 const hasReferences=review.referenceNames.length>0;
 $('reference-change-heading').textContent=hasReferences?'참고자료를 읽은 요청의 변경 확인':'문서 변경 확인';
 $('reference-change-request').textContent=review.request;
 $('reference-change-document').textContent=review.document.name;
 const sources=$('reference-change-sources');
 sources.textContent=review.referenceNames.join(', ');
 sources.hidden=!hasReferences;
 const sourcesLabel=sources.previousElementSibling;
 if(sourcesLabel instanceof HTMLElement)sourcesLabel.hidden=!hasReferences;
 const details=review.operations.map(operation=>describeReferenceOperation(operation,review));
 const list=details.map(({heading:title,description})=>{
  const item=document.createElement('li');
  const heading=document.createElement('strong');
  heading.textContent=title;
  item.append(heading);
  if(description){
   const details=document.createElement('pre');
   details.textContent=description;
   item.append(details);
  }
  return item;
 });
 const changes=$('reference-change-operations');
 changes.replaceChildren(...list);
 const structure=$<HTMLDetailsElement>('reference-change-structure');
 const structureItems=$('reference-change-structure-items');
 const preview=review.verifiedStructure;
 const lines=review.verifiedTableTopology?describeVerifiedTableTopology(review.verifiedTableTopology):preview?describeStructureChanges({beforeStructure:preview.before,afterStructure:preview.after,shapeFill:preview.shapeFill,nestedCaptionPreview:preview.nestedCaption,nestedCaptionAttachmentPreview:preview.nestedCaptionAttachment,nestedCaptionRemovalPreview:preview.nestedCaptionRemoval,
  reviewedCellTexts:details.flatMap(detail=>detail.reviewedCellText?[detail.reviewedCellText]:[]),
  ...sectionChangeReceipt(review.operations.length===1?review.operations[0]:undefined,review.document.nodes)}):[];
 structureItems.replaceChildren(...lines.map(line=>Object.assign(document.createElement('li'),{textContent:line})));
 structure.hidden=!lines.length;
 structure.open=lines.length>0;
 return new Promise((resolve,reject)=>{
  const cancel=()=>dialog.close('cancel');
  const close=()=>{
   signal.removeEventListener('abort',cancel);
   changes.replaceChildren();
   structureItems.replaceChildren();
   resolve(dialog.returnValue==='apply'&&!signal.aborted);
  };
  dialog.returnValue='cancel';
  dialog.addEventListener('close',close,{once:true});
  signal.addEventListener('abort',cancel,{once:true});
  try {
   dialog.showModal();
   dialog.querySelector<HTMLElement>('.reference-change-content')?.scrollTo(0,0);
   $('reference-change-cancel').focus();
  } catch(error) {
   dialog.removeEventListener('close',close);
   signal.removeEventListener('abort',cancel);
   changes.replaceChildren();
   structureItems.replaceChildren();
   reject(error);
  }
 });
}
