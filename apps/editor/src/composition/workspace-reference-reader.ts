import {readScopedReferences, type ExtractionCacheUpdate, type Reference} from '../adapters/files/references.ts';
import type {TemporaryReference} from '../adapters/files/temporary-references.ts';
import type {DocumentFrameClient} from '../adapters/iframe/document-client.ts';
import type {Folder} from '../adapters/storage/legacy-records.ts';
import type {RetrievalScope} from '../modules/references/public/index.ts';

type OpenReferenceDocument = {
  workspaceId: string;
  closed: boolean;
  api: Pick<DocumentFrameClient,'fileHandle'|'readOpenReference'|'snapshot'> | null;
};

type WorkspaceReferenceInput = {
  scope: RetrievalScope;
  selected: Reference[];
  folders: Folder[];
  reader: Pick<DocumentFrameClient,'readReference'|'readReferenceDetails'>;
  openDocuments?: () => readonly OpenReferenceDocument[];
  temporary?: TemporaryReference[];
  pdfOcr?: boolean;
  skipUnavailable?: true;
  request?: string;
};

export function readWorkspaceReferences(input: WorkspaceReferenceInput,signal: AbortSignal,cache?:ExtractionCacheUpdate) {
  const {scope,selected,folders,reader,openDocuments,temporary,pdfOcr}=input;
  const live=openDocuments?async (handle: FileSystemFileHandle)=>{
    for(const document of openDocuments()){
      if(document.closed||document.workspaceId!==scope.workspaceId)continue;
      const api=document.api,existing=api?.fileHandle();
      if(!api||!existing)continue;
      const same=await handle.isSameEntry(existing);
      signal.throwIfAborted();
      if(!same||document.closed||document.api!==api||api.fileHandle()!==existing)continue;
      if(api.readOpenReference)return api.readOpenReference();
      const snapshot=api.snapshot();
      return {revision:snapshot.revision,text:snapshot.plainText??snapshot.nodes.map(node=>node.text).join('\n')};
    }
  }:undefined;
  return readScopedReferences(scope,{selected,folders,live,temporary,skipUnavailable:input.skipUnavailable},
    bytes=>reader.readReferenceDetails?.(bytes)??reader.readReference(bytes),signal,{pdfOcr,cache,request:input.request});
}
