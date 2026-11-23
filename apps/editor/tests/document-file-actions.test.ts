import assert from 'node:assert/strict';
import test from 'node:test';
import {createDocumentFileActions} from '../src/composition/document-file-actions.ts';
import {closeDocumentFile,createFileActions,createProtectedRecoveryCleanup,planExitRecovery,queueRecoveryChange} from '../src/modules/document-files/public/index.ts';

function fixture() {
  const events: string[]=[];
  const file=new File([Uint8Array.of(11,22)],'fixture.hwp');
  const handle={
    async isSameEntry(other: FileSystemFileHandle){return other===handle;},
    async getFile(){events.push('read');return file;},
  } as FileSystemFileHandle;
  let workspace='first';
  let permission=async()=>true;
  let save=async()=> 'saved';
  const tab={workspaceId:workspace,closed:false,initialized:true,handle:undefined as FileSystemFileHandle|undefined,api:{
    fileHandle:()=>tab.handle??null,
    async open(bytes: Uint8Array,name:string,source?:FileSystemFileHandle){
      assert.deepEqual([...bytes],[11,22]);
      assert.equal(name,file.name);
      assert.equal(source,handle);
      events.push('open');
    },
    save:()=>save(),
  }};
  const tabs: (typeof tab)[]=[];
  let active:typeof tab|undefined;
  const actions=createDocumentFileActions({currentWorkspace:()=>workspace,tabs:()=>tabs,activeTab:()=>active,
    allowOpen:()=>true,allowSave:()=>true,permission:()=>permission(),select:selected=>{active=selected;events.push('select');},
    async create(){tabs.push(tab);active=tab;events.push('create');return tab;},
    async persist(){events.push('persist');},status:message=>events.push(message),
  });
  return {actions,handle,tab,tabs,events,changeWorkspace:()=>{workspace='second';active=undefined;},
    setPermission(value:typeof permission){permission=value;},setSave(value:typeof save){save=value;}};
}

test('the selected file stays bound and reopening it selects the same document tab',async()=>{
  const f=fixture();
  await f.actions.openBound(f.handle);
  assert.equal(f.tab.handle,f.handle);
  await f.actions.openBound(f.handle);
  assert.deepEqual(f.events,['read','create','open','persist','문서를 열었습니다.','select']);
});

test('a workspace switch while permission or a picker is pending prevents opening into the new workspace',async()=>{
  const f=fixture();
  f.setPermission(async()=>{f.changeWorkspace();return true;});
  await f.actions.openBound(f.handle);
  await f.actions.openBound(f.handle,'first');
  assert.deepEqual(f.events,[]);
});

test('manual save keeps the conflict message with the document that completed the save',async()=>{
  const f=fixture();
  await f.actions.openBound(f.handle);
  f.events.length=0;
  f.setSave(async()=> 'source-conflict');
  await f.actions.saveActive();
  assert.deepEqual(f.events,['persist','다른 프로그램에서 원본 파일을 변경했습니다. 다른 이름으로 저장하거나 원본을 다시 열어 주세요.']);
  f.events.length=0;
  f.setSave(async()=>{f.changeWorkspace();return 'saved';});
  await f.actions.saveActive();
  assert.deepEqual(f.events,['persist']);
});

test('concurrent picker wrappers for the same source open once and both callers finish',async()=>{
 const f=fixture();
 const other={...f.handle,isSameEntry:async(entry:FileSystemFileHandle)=>entry===f.handle} as FileSystemFileHandle;
 await Promise.all([f.actions.openBound(f.handle),f.actions.openBound(other)]);
 assert.deepEqual(f.events,['read','create','open','persist','문서를 열었습니다.','select']);
});

test('concurrent save clicks share one write and a failed save can be retried',async()=>{
 const f=fixture();await f.actions.openBound(f.handle);f.events.length=0;
 let calls=0, release!:(status:string)=>void;
 f.setSave(()=>{calls++;return new Promise<string>(done=>{release=done;});});
 const jobs=[f.actions.saveActive(),f.actions.saveActive()];assert.equal(calls,1);
 release('saved');await Promise.all(jobs);
 assert.deepEqual(f.events,['persist','파일에 저장했습니다.']);
 f.setSave(async()=>{throw Error('실패');});
 await assert.rejects(f.actions.saveActive(),/실패/);
 f.setSave(async()=>'saved');await f.actions.saveActive();
 assert.equal(f.events.filter(v=>v==='persist').length,2);
});

test('bound and unbound files enforce the same limit before reading or creating a tab',async()=>{
 const f=fixture();
 const file={size:64*1024*1024+1,get name(){return 'large.hwp';},arrayBuffer(){throw Error('unexpected read');}} as unknown as File;
 const handle={...f.handle,async getFile(){return file;}} as FileSystemFileHandle;
 await assert.rejects(f.actions.openFile(file),/64MB/);await assert.rejects(f.actions.openBound(handle),/64MB/);
 assert.deepEqual(f.events,[]);
});

test('provisional tab cleanup runs on a stale workspace or a failed file decode, never after a successful open',async()=>{
 for(const failure of ['scope','decode','none']){
  let workspace='w';
  const events:string[]=[];
  const api={fileHandle:()=>null,save:async()=>'saved',open:async()=>{events.push('open');if(failure==='decode')throw Error('decode');}};
  const tab={workspaceId:'w',closed:false,initialized:true,api};
  const file=new File(['fixture'],'test.hwpx');
  const actions=createFileActions({currentWorkspace:()=>workspace,tabs:()=>[],activeTab:()=>tab,allowOpen:()=>true,allowSave:()=>true,
   permission:async()=>true,select:()=>{},sameEntry:async()=>false,readFile:async()=>file,
   create:async()=>{if(failure==='scope')workspace='other';return tab;},
   provisionalCleanup:()=>async()=>{events.push('cleanup');},persist:async()=>{events.push('persist');},status:()=>{}});
  if(failure==='decode')await assert.rejects(actions.openFile(file),/decode/);else await actions.openFile(file);
  assert.deepEqual(events,failure==='scope'?['cleanup']:failure==='decode'?['open','cleanup']:['open','persist']);
 }
});

test('close after save checks the document instance and commits only the final clean version',async()=>{
 for(const mode of ['saved','switched','still-dirty','cancelled','changed-before-discard']){
  const before={id:'A',revision:1,dirty:true};let current={...before},closed:typeof before|undefined;
  const job=closeDocumentFile({capture:()=>({...current}),unchanged:v=>v.id===current.id&&v.revision===current.revision,
   sameDocument:v=>v.id===current.id,dirty:()=>current.dirty,
   choose:async()=>{if(mode==='changed-before-discard'){current.revision++;return 'discard';}return 'save';},
   save:async()=>{current={id:mode==='switched'?'B':'A',revision:2,dirty:mode==='still-dirty'};return mode==='cancelled'?'cancelled':'saved';},
   closeIfUnchanged:async v=>{closed=v;}});
  if(mode==='switched'||mode==='changed-before-discard')await assert.rejects(job,/문서가 바뀌었습니다/);else await job;
  assert.deepEqual(closed,mode==='saved'?{id:'A',revision:2,dirty:false}:undefined);
 }
});

test('queued recovery edits and protected-document cleanup use the last committed checkpoint after a failed write',async()=>{
 const tab={persist:Promise.resolve(),cachedDocument:'old' as string|undefined,pendingWrites:0,persistError:false};
 const expected:(string|undefined)[]=[];
 const failed=queueRecoveryChange(tab,async previous=>{expected.push(previous);throw Error('quota');});
 const saved=queueRecoveryChange(tab,async previous=>{expected.push(previous);return 'new';});
 const deleted=queueRecoveryChange(tab,async previous=>{expected.push(previous);return undefined;});
 assert.equal(tab.pendingWrites,3);
 await assert.rejects(failed,/quota/);await saved;await deleted;
 assert.deepEqual(expected,['old','old','new']);
 assert.equal(tab.pendingWrites,0);assert.equal(tab.cachedDocument,undefined);assert.equal(tab.persistError,false);
 await assert.rejects(queueRecoveryChange(tab,async()=>{throw Error('other window');}),/other window/);
 assert.equal(tab.cachedDocument,undefined);assert.equal(tab.persistError,true);
});

test('protecting a tab removes the last acknowledged plaintext copy even if protection changes again during a write',async()=>{
 const tab={persist:Promise.resolve(),cachedDocument:'initial' as string|undefined};
 const removed:(string|undefined)[]=[];
 const clear=createProtectedRecoveryCleanup<string,typeof tab>(async(_tab,expected)=>{removed.push(expected);},()=>{});
 const first=clear(tab);
 assert.equal(clear(tab),first);
 const write=queueRecoveryChange(tab,async()=> 'later plaintext');
 const second=clear(tab);
 assert.notEqual(second,first);
 await Promise.all([first,write,second]);
 assert.deepEqual(removed,['initial','later plaintext']);assert.equal(tab.cachedDocument,undefined);
});

test('desktop exit keeps dirty protected data open unless discarded, and a clean protected tab has no plaintext recovery',()=>{
 const tabs=[{id:'plain',dirty:false,protected:false},{id:'protected-clean',dirty:false,protected:true},
   {id:'plain-dirty',dirty:true,protected:false},{id:'protected-dirty',dirty:true,protected:true}];
 assert.throws(()=>planExitRecovery(tabs,'checkpoint',t=>t),{code:'PASSWORD_RECOVERY_BLOCKED'});
 const saved=planExitRecovery(tabs.slice(0,3),'checkpoint',t=>t);
 assert.deepEqual(saved.documents,[tabs[0],tabs[2]]);assert.deepEqual(saved.removals,[tabs[1]]);
 const discarded=planExitRecovery(tabs,'discard',t=>t);
 assert.deepEqual(discarded.documents,[tabs[0]]);
 assert.deepEqual(discarded.removals,[tabs[1],tabs[2],tabs[3]]);
 assert.deepEqual([...discarded.protectedTabs],[tabs[1],tabs[3]]);
});
