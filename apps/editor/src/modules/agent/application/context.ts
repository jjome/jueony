import type {WorkspaceState} from '../../workspace/public/index.ts';
import type {Snapshot} from '../../document/public/index.ts';
import type {Source,ReferenceFacade,RetrievalMode} from '../../references/public/index.ts';
import {chatOf} from '../../workspace/public/index.ts';
import type {ModelInput as LLMInput} from '../../connections/public/index.ts';
export function buildContext(state:WorkspaceState,workspaceId:string,chatId:string,document:Snapshot,references:Source[],request:string):LLMInput{
 const chat=chatOf(state,workspaceId,chatId);
 if(document.nodes.reduce((sum,n)=>sum+n.text.length,0)>120000)throw new Error('현재 문서는 전체 본문 문맥 한도 120,000자를 넘습니다.');
 const history=chat.messages.slice(-20).map(m=>({...m}));
 if(history.reduce((n,m)=>n+m.text.length,0)>40000)throw new Error('최근 대화가 너무 깁니다. 새 채팅에서 요청해 주세요.');
 if(references.reduce((n,s)=>n+s.text.length,0)>120000)throw new Error('참고 자료 한도 120,000자를 넘습니다. 자료를 줄여 주세요.');
 let modelDocument=document;
 if(Object.hasOwn(document,'nestedTopCaptionRemovalTemplateEvidence')||
    Object.hasOwn(document,'nestedBottomCaptionAttachmentTemplateEvidence')){
  const {nestedTopCaptionRemovalTemplateEvidence:_localRemovalEvidence,
    nestedBottomCaptionAttachmentTemplateEvidence:_localAttachmentEvidence,...shareable}=document;
  modelDocument=shareable;
 }
 return {request,document:modelDocument,references,history};
}

/** Opt-in retrieval; the default buildContext continues sending the full selected sources. */
export async function buildRetrievedContext(state:WorkspaceState,workspaceId:string,chatId:string,document:Snapshot,references:Source[],request:string,signal:AbortSignal|undefined,retrieval:ReferenceFacade,mode:RetrievalMode='lexical'){
 const context=buildContext(state,workspaceId,chatId,document,references,request);
 signal?.throwIfAborted();
 const selected=await retrieval.retrieve({workspaceId,chatId},references,request,signal,mode);
 return {context:{...context,references:selected.references},retrieval:selected.retrieval};
}
