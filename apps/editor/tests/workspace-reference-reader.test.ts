import assert from 'node:assert/strict';
import test from 'node:test';
import type {Reference} from '../src/adapters/files/references.ts';
import type {Folder} from '../src/adapters/storage/legacy-records.ts';
import {readWorkspaceReferences} from '../src/composition/workspace-reference-reader.ts';
import {createFolderRegistration,type ExtractedReference,type RegisteredFolder} from '../src/modules/references/public/index.ts';

function fixture() {
  const scope={workspaceId:'work',chatId:'chat'};
  const file=new File(['디스크에 저장한 자료'],'reference.txt');
  let fileReads=0;
  const handle={kind:'file',name:file.name,queryPermission:async()=> 'granted',
    async getFile(){fileReads++;return file;},async isSameEntry(other:FileSystemFileHandle){return other===handle;},
  } as FileSystemFileHandle;
  const input={scope,selected:[{workspaceId:scope.workspaceId,id:'selected',rootId:'root',path:'folder/reference.txt',handle}] as Reference[],
    folders:[{id:'root',workspaceId:scope.workspaceId,handle:{queryPermission:async()=> 'granted'}}] as Folder[],
    reader:{async readReference(){throw new Error('TXT is decoded without the document engine');}},
  };
  const api={fileHandle:()=>handle,readOpenReference:()=>({revision:'live',text:'저장하지 않은 최신 내용'}),
    snapshot:()=>{throw new Error('A live extraction should take precedence over the older fallback');},
  };
  return {input,handle,api,fileReads:()=>fileReads};
}

test('registration keeps a native handle in each authorized workspace and a different workspace cannot unlink it',async()=>{
 let rows:RegisteredFolder<string>[]=[];
 let writes=0;
 const registration=createFolderRegistration<string>({
   createId:()=>String(writes+1),sameEntry:async(left,right)=>left===right,
   update:async(workspaceId,change)=>{
     if(workspaceId==='closed')return false;
     const next=await change(rows);
     if(next===rows)return false;
     rows=next;writes++;return true;
   },
 });
 assert.equal(await registration.link('a','자료','handle'),'linked');
 assert.equal(await registration.link('a','다른 표시명','handle'),'duplicate');
 assert.equal(await registration.link('closed','자료','handle'),'inactive');
 assert.equal(await registration.unlink('b',rows[0].id),false);
 assert.equal(await registration.link('b','자료','handle'),'linked');
 assert.equal(await registration.unlink('a',rows[0].id),true);
 assert.deepEqual(rows.map(item=>[item.workspaceId,item.name,item.handle]),[['b','자료','handle']]);
 assert.equal(writes,3);
});

test('mixed-owner registrations fail before any valid file is opened and a selected handle must resolve under its registered root',async()=>{
 const f=fixture(),signal=new AbortController().signal;
 const selected=f.input.selected[0];
 await assert.rejects(readWorkspaceReferences({...f.input,selected:[selected,{...selected,workspaceId:'other'}]},signal),/다른 업무/);
 const attachment={id:'attachment:test',workspaceId:'work',chatId:'other',file:new File(['합성 자료'],'a.txt')};
 await assert.rejects(readWorkspaceReferences({...f.input,temporary:[attachment]},signal),/임시 첨부/);
 assert.equal(f.fileReads(),0);
 for(const resolved of [null,['elsewhere','reference.txt']]){
   const root={...f.input.folders[0],name:'folder',handle:{queryPermission:async()=>'granted',resolve:async()=>resolved}} as unknown as Folder;
   await assert.rejects(readWorkspaceReferences({...f.input,folders:[root]},signal),/등록한 폴더 위치/);
   assert.deepEqual(await readWorkspaceReferences({...f.input,folders:[root],skipUnavailable:true},signal),[]);
 }
 assert.equal(f.fileReads(),0);
 const valid={...f.input.folders[0],name:'folder',handle:{queryPermission:async()=>'granted',resolve:async()=>['reference.txt']}} as unknown as Folder;
 assert.equal((await readWorkspaceReferences({...f.input,folders:[valid]},signal))[0].text,'디스크에 저장한 자료');
 assert.equal(f.fileReads(),1);
});

test('identical selected bytes parse once per scope and failed or cancelled reads never publish partial extraction records',async()=>{
 const f=fixture();
 const attachment=(name:string,value:string,chatId='chat')=>({id:'attachment:'+name,workspaceId:'work',chatId,file:new File([value],name+'.hwpx')});
 const twins=[attachment('a','ok'),attachment('b','ok')];
 let reads=0;
 const reader={async readReference(bytes:Uint8Array){
   reads++;const value=new TextDecoder().decode(bytes);
   if(value==='bad')throw Error('invalid native text');
   return value;
 }};
 const read=(chatId:string,temporary:typeof twins,cache:{previous:Map<string,ExtractedReference>;next:Map<string,ExtractedReference>},signal=new AbortController().signal)=>
   readWorkspaceReferences({...f.input,selected:[],scope:{workspaceId:'work',chatId},temporary,reader},signal,cache);
 const first={previous:new Map(),next:new Map()};
 const sources=await read('chat',twins,first);
 assert.equal(reads,1);assert.equal(first.next.size,1);
 assert.equal(sources.length,2);assert.notEqual(sources[0].id,sources[1].id);assert.equal(sources[0].sha256,sources[1].sha256);
 await read('chat',twins,{previous:first.next,next:new Map()});assert.equal(reads,1);
 await read('next',[attachment('c','ok','next')],{previous:first.next,next:new Map()});assert.equal(reads,2);
 const failed={previous:new Map(),next:new Map()};
 await assert.rejects(read('chat',[twins[0],attachment('bad','bad')],failed),/invalid native text/);
 assert.equal(failed.next.size,0);
 const controller=new AbortController();
 const cancelling={async readReference(){controller.abort();return '버린 결과';}};
 await assert.rejects(readWorkspaceReferences({...f.input,selected:[],temporary:twins,reader:cancelling},controller.signal,failed),{name:'AbortError'});
 assert.equal(failed.next.size,0);
});

test('a caller changing its selected array while a file is being read cannot add an unregistered source to the running request',async()=>{
 const f=fixture(), refs=[...f.input.selected];
 let foreignReads=0;
 const original=f.handle.getFile.bind(f.handle);
 f.handle.getFile=async()=>{
   refs.push({...refs[0],workspaceId:'foreign',id:'foreign',path:'foreign.txt',handle:{
     ...f.handle,getFile:async()=>{foreignReads++;return new File(['다른 업무'],'foreign.txt');}
   } as FileSystemFileHandle});
   return original();
 };
 const sources=await readWorkspaceReferences({...f.input,selected:refs},new AbortController().signal);
 assert.deepEqual(sources.map(item=>item.text),['디스크에 저장한 자료']);
 assert.equal(foreignReads,0);
});

test('folder permission lost during a later source read excludes the earlier source before publishing',async()=>{
 for(const background of [true,false]){
  const f=fixture(),entered=Promise.withResolvers<void>(),release=Promise.withResolvers<void>();
  let permission='granted';
  const first={...f.input.folders[0],handle:{queryPermission:async()=>permission}} as unknown as Folder;
  const second={...f.input.folders[0],id:'allowed',handle:{queryPermission:async()=> 'granted'}} as unknown as Folder;
  const file={...f.handle,name:'allowed.txt',async getFile(){
   entered.resolve();await release.promise;
   return new File(['계속 허용된 자료'],'allowed.txt');
  }};
  const data={...f.input,folders:[first,second],
   selected:[...f.input.selected,{...f.input.selected[0],id:'allowed-source',rootId:second.id,path:'allowed/allowed.txt',handle:file}],
   ...(background?{skipUnavailable:true as const}:{})};
  const cache={previous:new Map<string,ExtractedReference>(),next:new Map<string,ExtractedReference>()};
  const reading=readWorkspaceReferences(data,new AbortController().signal,cache);
  await entered.promise;
  permission='denied';
  release.resolve();
  if(background){
   assert.deepEqual((await reading).map(source=>source.text),['계속 허용된 자료']);
   assert.deepEqual([...cache.next.values()].map(item=>item.text),['계속 허용된 자료']);
  }else{
   await assert.rejects(reading,/권한/);
   assert.equal(cache.next.size,0);
  }
 }
});

test('only sources that remain authorized consume the background text budget',async t=>{
 const permittedText='계속 승인된 자료의 확인 금액은 21만원입니다.';
 for(const mode of ['background-revoked','background-authorized','foreground-revoked'])await t.test(mode,async()=>{
  const f=fixture(),entered=Promise.withResolvers<void>(),release=Promise.withResolvers<void>();
  let granted=true;
  const owner={...f.input.folders[0],handle:{queryPermission:async()=>granted?'granted':'denied'}} as unknown as Folder;
  const neighbor={...f.input.folders[0],id:'neighbor'};
  const large={...f.input.selected[0],handle:{...f.handle,getFile:async()=>new File(['가'.repeat(119_990)],f.handle.name)}};
  const permitted={...f.input.selected[0],id:'neighbor-source',rootId:neighbor.id,path:'neighbor/permitted.txt',
   handle:{...f.handle,async getFile(){entered.resolve();await release.promise;return new File([permittedText],'permitted.txt');}}};
  const cache={previous:new Map<string,ExtractedReference>(),next:new Map<string,ExtractedReference>()};
  const result=readWorkspaceReferences({...f.input,folders:[owner,neighbor],selected:[large,permitted],
   skipUnavailable:mode!=='foreground-revoked'},new AbortController().signal,cache);
  await entered.promise;
  granted=mode==='background-authorized';
  release.resolve();
  if(mode==='background-revoked'){
   assert.deepEqual((await result).map(source=>source.text),[permittedText]);
   assert.deepEqual([...cache.next.values()].map(value=>value.text),[permittedText]);
  }else{
   await assert.rejects(result,mode==='background-authorized'?/120,000/u:/권한/u);
   assert.equal(cache.next.size,0);
  }
 });
});

test('a user request prefers an open reference in its own workspace, while background indexing reads disk',async()=>{
  const f=fixture(),signal=new AbortController().signal;
  const openDocuments=()=>[
    {workspaceId:'other-work',closed:false,api:{...f.api,readOpenReference:()=>{throw new Error('Foreign workspace was read');}}},
    {workspaceId:f.input.scope.workspaceId,closed:true,api:{...f.api,readOpenReference:()=>{throw new Error('Closed tab was read');}}},
    {workspaceId:f.input.scope.workspaceId,closed:false,api:f.api},
  ];
  const [live]=await readWorkspaceReferences({...f.input,openDocuments},signal);
  assert.equal(live.text,'저장하지 않은 최신 내용');
  assert.deepEqual(live.sourceVersion,{kind:'open-document',revision:'live'});
  assert.equal(f.fileReads(),0);
  const [disk]=await readWorkspaceReferences(f.input,signal);
  assert.equal(disk.text,'디스크에 저장한 자료');
  assert.equal(disk.sourceVersion,undefined);
  assert.equal(f.fileReads(),1);
});

test('revoking the request during a live tab identity check discards the result before reading the tab or file',async()=>{
  const f=fixture(),controller=new AbortController();
  f.handle.isSameEntry=async()=>{controller.abort();return true;};
  const openDocuments=()=>[{workspaceId:f.input.scope.workspaceId,closed:false,api:{...f.api,readOpenReference:()=>{throw new Error('Revoked tab was read');}}}];
  await assert.rejects(readWorkspaceReferences({...f.input,openDocuments},controller.signal),{name:'AbortError'});
  assert.equal(f.fileReads(),0);
});

test('a tab bound to a different file during identity comparison cannot provide the selected source',async()=>{
  const f=fixture();
  let currentHandle=f.handle;
  f.handle.isSameEntry=async()=>{currentHandle={} as FileSystemFileHandle;return true;};
  const api={...f.api,fileHandle:()=>currentHandle,readOpenReference:()=>{throw new Error('Unrelated open document was read');}};
  const openDocuments=()=>[{workspaceId:f.input.scope.workspaceId,closed:false,api}];
  const [source]=await readWorkspaceReferences({...f.input,openDocuments},new AbortController().signal);
  assert.equal(source.text,'디스크에 저장한 자료');
  assert.equal(f.fileReads(),1);
});

test('background refresh keeps valid siblings while excluding missing or revoked references',async()=>{
  const f=fixture(),signal=new AbortController().signal;
  const revokedRoot={id:'revoked',workspaceId:f.input.scope.workspaceId,handle:{queryPermission:async()=> 'denied'}} as Folder;
  const expiredFile={...f.handle,async getFile(){throw new DOMException('Missing','NotFoundError');}};
  const missing={...f.input.selected[0],id:'missing',path:'folder/missing.txt',handle:expiredFile};
  const revoked={...f.input.selected[0],id:'revoked-child',rootId:revokedRoot.id};
  const selected=[missing,revoked,...f.input.selected],folders=[...f.input.folders,revokedRoot];
  const valid=await readWorkspaceReferences({...f.input,selected,folders,skipUnavailable:true},signal);
  assert.deepEqual(valid.map(source=>source.id),['root/folder/reference.txt']);
  assert.equal(f.fileReads(),1);
  await assert.rejects(readWorkspaceReferences({...f.input,selected,folders},signal),{name:'NotFoundError'});
  await assert.rejects(readWorkspaceReferences({...f.input,selected:[revoked],folders},signal),/권한/);
  await assert.rejects(readWorkspaceReferences({...f.input,selected:[{...revoked,workspaceId:'other'}],folders,skipUnavailable:true},signal),/다른 업무/);
  assert.equal(f.fileReads(),1);
});

test('an unsupported file or corrupt text in a selected directory cannot erase the healthy background index',async()=>{
  const f=fixture(),signal=new AbortController().signal;
  const bad=new File([new Uint8Array([0xc3,0x28])],'broken.txt');
  const broken={...f.handle,name:bad.name,getFile:async()=>bad};
  const binary={...f.handle,name:'picture.png',getFile:async()=>{throw new Error('Unsupported bytes must not be opened');}};
  const directory={kind:'directory',name:'folder',queryPermission:async()=>'granted',
    async *entries(){for(const handle of [f.handle,binary,broken])yield [handle.name,handle];},
  } as unknown as FileSystemDirectoryHandle;
  const root:Folder={id:'root',name:directory.name,workspaceId:'work',handle:directory};
  const selected=[{id:'root/folder',path:root.name,rootId:root.id,workspaceId:root.workspaceId,handle:directory}];
  assert.deepEqual((await readWorkspaceReferences({...f.input,folders:[root],selected,skipUnavailable:true},signal)).map(source=>source.text),['디스크에 저장한 자료']);
  await assert.rejects(readWorkspaceReferences({...f.input,folders:[root],selected},signal),/미지원 참고 파일/);
  const brokenSelection={...f.input.selected[0],id:'broken',path:'folder/broken.txt',handle:broken};
  await assert.rejects(readWorkspaceReferences({...f.input,selected:[brokenSelection]},signal),TypeError);
  const tooMany=Array.from({length:21},(_,index)=>({...brokenSelection,id:String(index),path:'folder/'+index+'.txt'}));
  await assert.rejects(readWorkspaceReferences({...f.input,selected:tooMany,skipUnavailable:true},signal),/20개/);
});
