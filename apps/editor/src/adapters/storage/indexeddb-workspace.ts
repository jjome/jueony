import { validateAppState } from './legacy-state-validator.ts';
import { initialState, interruptRuns } from './legacy-records.ts';
import type { AppState, SavedDocument } from './legacy-records.ts';
import { createSerializedWriter } from './serialized-writer.ts';
import { recoveryIntegrity,sealRecoveryRecord } from './recovery-integrity.ts';
import { assertRecoveryRecord } from '../../modules/document-files/public/index.ts';
import { captureWorkspaceState, mergeWorkspaceState } from './workspace-state-merge.ts';
import { sameStoredValue } from './stored-value.ts';
import type { WorkspaceState, WorkspaceRepositoryPort } from '../../modules/workspace/public/index.ts';
import type { HostLayout, HostLayoutRepository } from '../../modules/preferences/public/index.ts';

// The legacy physical envelope remains v1. Domain modules never write separate
// stale copies of its slices; all aggregate/document transactions share this queue.
const writer = createSerializedWriter();
const checkpointTokenPattern=/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/u;
const recoveryWriteFailure='로컬 저장에 실패했습니다. 기존 복구본을 보존했습니다.';
function recoveryStorageError(error:DOMException|null):Error {
  return new Error(error?.name==='QuotaExceededError'
    ? '기기 저장 공간이 부족해 로컬 복구본을 저장하지 못했습니다. 기존 복구본을 보존했습니다.'
    : recoveryWriteFailure);
}
type CheckpointKey={id:string;workspaceId:string};
type CheckpointTarget=CheckpointKey&{expected:SavedDocument|undefined};
type CheckpointUpdate={document:SavedDocument;expected:SavedDocument|undefined};
const checkpointFields=[
  'id','workspaceId','name','bytes','dirty','updatedAt','integrity','checkpointToken','viewUpdatedAt','view',
] as const satisfies readonly (keyof SavedDocument)[];

function recoveryConflict():Error {
  return Error('다른 창에서 복구본이 바뀌었습니다. 열린 문서와 최신 복구본을 비교해 주세요.');
}

function withNewCheckpoint(document:SavedDocument):SavedDocument {
  return {...sealRecoveryRecord(document),checkpointToken:crypto.randomUUID()};
}

function mergeCheckpointFields(snapshot:SavedDocument,current:SavedDocument|undefined):SavedDocument {
  if(!current)return snapshot;
  // The transaction owns the documented v1 fields. Preserve additive fields
  // from the latest record when saving or compensating a failed exit.
  const merged={...current};
  for(const field of [...checkpointFields,'fileConnection'] as const){
    if(Object.hasOwn(snapshot,field))Reflect.set(merged,field,snapshot[field]);
    else Reflect.deleteProperty(merged,field);
  }
  return merged;
}

export class WorkspaceStore implements WorkspaceRepositoryPort, HostLayoutRepository {
  private db!: IDBDatabase;
  private baseline?: AppState;
  private hadState = false;
  async open(documentWindow?: string): Promise<void> {
    if(documentWindow!==undefined&&!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(documentWindow))throw new Error('문서 창 저장소 식별자가 올바르지 않습니다.');
    this.db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open(documentWindow?'jueony-document-window-'+documentWindow:'jueony-workspaces', 1);
      let blocked=false;
      request.onupgradeneeded = () => {
        request.result.createObjectStore('state');
        request.result.createObjectStore('documents', { keyPath: 'id' });
      };
      request.onsuccess = () => {
        const database=request.result;
        if(blocked){database.close();return;}
        database.onversionchange=()=>database.close();
        resolve(database);
      };
      request.onerror = () => reject(new Error('로컬 업무 저장소를 열지 못했습니다.'));
      request.onblocked = () => {
        blocked=true;
        reject(new Error('다른 창이 로컬 업무 저장소를 사용 중입니다. 창을 닫은 뒤 다시 열어 주세요.'));
      };
    });
  }
  private request<T>(store: string, mode: IDBTransactionMode, action: (store: IDBObjectStore) => IDBRequest<T>): Promise<T> {
    return writer.run(() => new Promise<T>((resolve, reject) => {
      const transaction = this.db.transaction(store, mode);
      const request = action(transaction.objectStore(store));
      let value: T;
      request.onsuccess = () => { value = request.result; };
      transaction.oncomplete = () => resolve(value);
      transaction.onerror = transaction.onabort = () => reject(new Error('로컬 저장에 실패했습니다. 브라우저 저장 공간을 확인해 주세요.'));
    }));
  }
  async load(): Promise<AppState> {
    const raw = await this.request<unknown>('state', 'readonly', store => store.get('current'));
    const state = validateAppState(raw === undefined ? initialState() : raw);
    this.baseline = captureWorkspaceState(state);
    this.hadState = raw !== undefined;
    interruptRuns(state);
    return state;
  }
  saveWorkspace({activeWorkspaceId, workspaces, chats}: WorkspaceState): Promise<void> {
    const slice = structuredClone({activeWorkspaceId, workspaces, chats});
    return this.commitState(base => ({...base, ...slice}));
  }
  saveLayout({split, agentWidth, sidebarHidden, focusMode}: HostLayout): Promise<void> {
    return this.commitState(base => ({...base, split, agentWidth, sidebarHidden, focusMode}));
  }
  async save(state: AppState): Promise<void> {
    const snapshot = captureWorkspaceState(state);
    await this.commitState(() => snapshot);
  }
  private async commitState(propose: (base: AppState) => AppState): Promise<void> {
    await writer.run(async () => {
      const base = this.baseline ?? initialState();
      const snapshot = propose(base);
      await new Promise<void>((resolve, reject) => {
        const tx = this.db.transaction('state', 'readwrite');
        const store = tx.objectStore('state'), read = store.get('current');
        let failure: unknown;
        tx.oncomplete = () => resolve();
        tx.onabort = () => reject(failure ?? new Error('로컬 저장에 실패했습니다. 브라우저 저장 공간을 확인해 주세요.'));
        read.onsuccess = () => {
          try {
            if (read.result === undefined) {
              if (this.hadState) throw new Error('다른 창에서 업무 저장소를 비웠습니다. 최신 상태를 다시 열어 주세요.');
              store.put(validateAppState(snapshot), 'current');
            } else {
              store.put(mergeWorkspaceState(base, snapshot, validateAppState(read.result)), 'current');
            }
          } catch (error) {
            failure = error instanceof DOMException ? undefined : error;
            tx.abort();
          }
        };
      });
      // The caller still holds its own window's view. Adopting another window's
      // snapshot here would turn its edits into local reversions on the next save.
      this.baseline = snapshot;
      this.hadState = true;
    });
  }
  /** Give a legacy checkpoint a token in the same transaction that reads it. */
  async openDocumentCheckpoint(key:CheckpointKey):Promise<SavedDocument> {
    const [change]=await this.mutateRecovery([key],(target,current)=>{
      if(!current)throw recoveryConflict();
      assertRecoveryRecord(current,target.workspaceId,recoveryIntegrity);
      if(current.checkpointToken!==undefined&&!checkpointTokenPattern.test(current.checkpointToken))throw recoveryConflict();
      const after=current.checkpointToken===undefined?{...current,checkpointToken:crypto.randomUUID()}:current;
      return {...target,before:current,after};
    });
    return change.after!;
  }
  async saveDocument(document:SavedDocument,expected:SavedDocument|undefined):Promise<SavedDocument> {
    const snapshot=withNewCheckpoint(document);
    const captured=structuredClone(expected);
    const [change]=await this.mutateRecovery([snapshot],(key,current)=>{
      if(!sameCheckpoint(current,captured))throw recoveryConflict();
      return {id:key.id,workspaceId:key.workspaceId,before:current,after:mergeCheckpointFields(snapshot,current)};
    });
    return change.after!;
  }
  async documents(workspaceId: string): Promise<SavedDocument[]> {
    const records = await this.request<SavedDocument[]>('documents', 'readonly', store => store.getAll());
    return records.filter(document => document?.workspaceId === workspaceId);
  }
  /** Close or intentional discard may remove only the checkpoint that this tab owns. */
  async removeDocumentIfUnchanged(id:string,workspaceId:string,expected:SavedDocument|undefined):Promise<void>{
    const captured=structuredClone(expected);
    await this.mutateRecovery([{id,workspaceId}],(key,current)=>{
      if(!sameCheckpoint(current,captured))throw recoveryConflict();
      return{id:key.id,workspaceId:key.workspaceId,before:current,after:undefined};
    });
  }
  /** Dirty deletions and clean checkpoints commit together. The token contains
   * exact prior/committed values so an IPC failure can compensate with CAS. */
  async commitExitRecovery(removals:CheckpointTarget[],updates:CheckpointUpdate[]):Promise<RecoveryExitChange[]> {
    const changes=[...removals.map(({id,workspaceId,expected})=>({id,workspaceId,expected:structuredClone(expected),after:undefined})),
      ...updates.map(({document,expected})=>({id:document.id,workspaceId:document.workspaceId,expected:structuredClone(expected),after:withNewCheckpoint(document)}))];
    return this.mutateRecovery(changes,(key,current)=>{
      const {expected,after}=changes.find(change=>change.id===key.id)!;
      if(!sameCheckpoint(current,expected))throw recoveryConflict();
      return{id:key.id,workspaceId:key.workspaceId,before:current,after:after&&mergeCheckpointFields(after,current)};
    });
  }
  async rollbackExitRecovery(changes:RecoveryExitChange[]):Promise<void>{
    const captured=structuredClone(changes);
    await this.mutateRecovery(captured,(key,current)=>{
      const change=captured.find(change=>change.id===key.id)!;
      if(!sameCheckpoint(current,change.after))throw Error('새 복구본이 있어 이전 내용으로 덮어쓰지 않았습니다.');
      return{id:key.id,workspaceId:key.workspaceId,before:current,after:change.before&&mergeCheckpointFields(change.before,current)};
    });
  }
  async verifyExitRecovery(changes:RecoveryExitChange[]):Promise<void>{
    const expected=structuredClone(changes),actual=await this.request<SavedDocument[]>('documents','readonly',store=>store.getAll());
    for(const change of expected)if(!sameCheckpoint(actual.find(record=>record.id===change.id),change.after))throw Error('종료 복구본의 실제 저장 결과가 일치하지 않습니다.');
  }
  private mutateRecovery(keys:CheckpointKey[],plan:(key:CheckpointKey,current:SavedDocument|undefined)=>RecoveryExitChange):Promise<RecoveryExitChange[]> {
    if(keys.some(k=>!k.id||!k.workspaceId)||new Set(keys.map(k=>k.id)).size!==keys.length)return Promise.reject(new Error('복구 문서 식별자가 올바르지 않습니다.'));
    if(!keys.length)return Promise.resolve([]);
    return writer.run(()=>new Promise((resolve,reject)=>{
      const tx=this.db.transaction('documents','readwrite',{durability:'strict'});
      if(tx.durability!=='strict'){tx.abort();throw Error('이 브라우저에서 문서 복구 저장을 확인할 수 없습니다.');}
      const store=tx.objectStore('documents'),changes:RecoveryExitChange[]=[];let pending=keys.length,failure:unknown;
      tx.oncomplete=()=>resolve(changes);
      tx.onabort=()=>reject(failure??recoveryStorageError(tx.error));
      const abort=(error:unknown)=>{failure=error instanceof DOMException?recoveryStorageError(error):error;try{tx.abort();}catch{reject(failure);}};
      try{for(const key of keys){const request=store.get(key.id);request.onsuccess=()=>{try{
        const current=request.result as SavedDocument|undefined;
        if(current&&current.workspaceId!==key.workspaceId)throw Error('다른 업무의 복구본이므로 변경하지 않았습니다.');
        changes.push(plan(key,current));
        if(--pending===0)for(const change of changes){
          if(change.after===change.before)continue;
          if(change.after)store.put(change.after);else store.delete(change.id);
        }
      }catch(error){abort(error);}};}}catch(error){abort(error);}
    }));
  }
}
export type RecoveryExitChange={id:string;workspaceId:string;before?:SavedDocument;after?:SavedDocument};
function sameCheckpoint(current:SavedDocument|undefined,expected:SavedDocument|undefined):boolean {
 if(!current||!expected)return current===expected;
 const currentFile=current.fileConnection,expectedFile=expected.fileConnection;
 // Browsers return a new handle wrapper on each IDB read. The version is changed
 // on every application write and binds the opaque handle to this checkpoint.
 if(!current.checkpointToken||!checkpointTokenPattern.test(current.checkpointToken)||current.checkpointToken!==expected.checkpointToken)return false;
 if(Boolean(currentFile)!==Boolean(expectedFile)||currentFile?.fingerprint!==expectedFile?.fingerprint||currentFile?.handle?.name!==expectedFile?.handle?.name)return false;
 return checkpointFields.every(field=>sameStoredValue(current[field],expected[field]));
}
