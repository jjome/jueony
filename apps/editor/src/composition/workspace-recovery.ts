import {recoveryIntegrity} from '../adapters/storage/recovery-integrity.ts';
import type {SavedDocument} from '../mvp/model.ts';
import {partitionRecoveryRecords} from '../modules/document-files/public/index.ts';

export function createWorkspaceRecovery(options:{
  read(workspaceId:string):Promise<SavedDocument[]>;
  order(workspaceId:string,records:SavedDocument[]):SavedDocument[];
  isOpen(documentId:string):boolean;
  open(workspaceId:string,record:SavedDocument):Promise<unknown>;
  onError(error:unknown):void;
}){
  // An empty set marks a completed initial scan. Keep only records whose
  // earlier attempt failed before a tab claimed the checkpoint.
  const unopenedByWorkspace=new Map<string,ReadonlySet<string>>();
  return async function restoreWorkspace(workspaceId:string){
    const previous=unopenedByWorkspace.get(workspaceId);
    if(previous?.size===0)return;
    const records=await options.read(workspaceId);
    const candidates=previous?records.filter(record=>previous.has(record?.id)):records;
    const {valid,errors}=partitionRecoveryRecords(candidates,workspaceId,recoveryIntegrity);
    const unopened=new Set<string>();
    for(const error of errors)options.onError(error);
    for(const document of options.order(workspaceId,valid)){
      if(options.isOpen(document.id))continue;
      try{await options.open(workspaceId,document);}
      catch(error){
        if(!options.isOpen(document.id))unopened.add(document.id);
        options.onError(error);
      }
    }
    unopenedByWorkspace.set(workspaceId,unopened);
  };
}
