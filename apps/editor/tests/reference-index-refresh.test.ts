import assert from 'node:assert/strict';
import test from 'node:test';
import {mkdtemp, readFile, readdir, rmdir, unlink, writeFile} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {createReferenceIndexRefresh} from '../src/composition/reference-index-refresh.ts';
import {createReferenceFileObserver} from '../src/adapters/browser/reference-file-observer.ts';
import {readWorkspaceReferences} from '../src/composition/workspace-reference-reader.ts';

test('a refresh requested during cancellation runs once with the current scope when the earlier I/O settles',async()=>{
  const written:string[]=[];
  const observed:string[]=[];
  let workspaceId='previous';
  let release!:()=>void;
  const previousRead=new Promise<void>(resolve=>{release=resolve;});
  const refresh=createReferenceIndexRefresh(()=>{
    const chosen=workspaceId;
    return {scope:{workspaceId:chosen,chatId:'chat'},async readSources(){
      observed.push(chosen);
      if(chosen==='previous')await previousRead;
      return [];
    }};
  },{
    async refreshIndex(scope){written.push(scope.workspaceId);},
    async clearIndex(){throw Error('Cancellation must not clear a different scope');},
  });
  const former=refresh.refresh();
  await Promise.resolve();
  assert.deepEqual(observed,['previous']);
  refresh.cancel();
  workspaceId='current';
  const next=refresh.refresh();
  const repeated=refresh.refresh();
  release();
  await Promise.all([former,next,repeated]);
  assert.deepEqual(observed,['previous','current']);
  assert.deepEqual(written,['current']);
});

test('an observed deletion and creation supersede an in-flight disk scan before it writes the index',async t=>{
  const directory=await mkdtemp(join(tmpdir(),'jueony-n035-'));
  const oldName='old.txt',currentName='current.txt';
  const oldPath=join(directory,oldName),currentPath=join(directory,currentName);
  t.after(async()=>{
    for(const path of [oldPath,currentPath])await unlink(path).catch(error=>{if(error.code!=='ENOENT')throw error;});
    await rmdir(directory);
  });
  await writeFile(oldPath,'중간 금액 935천원');
  const oldRead=Promise.withResolvers<void>(), releaseOld=Promise.withResolvers<void>();
  const newRead=Promise.withResolvers<void>(), releaseNew=Promise.withResolvers<void>();
  const observed=Promise.withResolvers<void>();
  let notify!:(records:readonly {type:string}[])=>void;
  class Observer {
    constructor(callback:typeof notify){notify=callback;}
    async observe(_handle:FileSystemHandle,options:{recursive:boolean}){assert.equal(options.recursive,true);}
    disconnect(){}
  }
  const handle={kind:'directory',name:'root',queryPermission:async()=> 'granted',async *entries(){
    for(const name of await readdir(directory))yield [name,{
      kind:'file',name,async getFile(){
        const bytes=await readFile(join(directory,name));
        if(name===oldName){oldRead.resolve();await releaseOld.promise;}
        if(name===currentName){newRead.resolve();await releaseNew.promise;}
        return new File([new Uint8Array(bytes)],name);
      },
    }];
  }} as unknown as FileSystemDirectoryHandle;
  const scope={workspaceId:'work',chatId:'chat'};
  const folder={id:'root',workspaceId:scope.workspaceId,name:handle.name,handle};
  const selected=[{id:'picked-root',workspaceId:folder.workspaceId,rootId:folder.id,path:folder.name,handle}];
  const writes:{name:string;text:string}[][]=[];
  const refresh=createReferenceIndexRefresh(()=>({scope,readSources:(signal,cache)=>readWorkspaceReferences({
    scope,selected,folders:[folder],reader:{async readReference(){throw Error('TXT uses the local parser');}},skipUnavailable:true,
  },signal,cache)}),{
    async refreshIndex(writtenScope,sources){assert.deepEqual(writtenScope,scope);writes.push(sources.map(({name,text})=>({name,text})));},
    async clearIndex(){assert.fail('An obsolete scan must not clear the index');},
  });
  let next:Promise<void>|undefined;
  const watcher=createReferenceFileObserver(()=>{next=refresh.refresh('filesystem-change');observed.resolve();},Observer,0);
  t.after(()=>watcher.stop());
  await watcher.watch(scope.workspaceId,selected,[folder]);
  const initial=refresh.refresh();
  await oldRead.promise;
  await unlink(oldPath);
  await writeFile(currentPath,'현재 금액 47826천원');
  notify([{type:'disappeared'},{type:'appeared'}]);
  await observed.promise;
  releaseOld.resolve();
  await newRead.promise;
  const interim=structuredClone(writes);
  releaseNew.resolve();
  await Promise.all([initial,next]);
  assert.deepEqual(interim,[]);
  assert.deepEqual(writes,[[{name:'root/current.txt',text:'현재 금액 47826천원'}]]);
});

test('an observed change waits for a write that already entered the index port before replacing it',async()=>{
  const firstPort=Promise.withResolvers<void>(),releaseFirst=Promise.withResolvers<void>();
  const calls:string[]=[];
  const scope={workspaceId:'work',chatId:'chat'};
  let version='before';
  const refresh=createReferenceIndexRefresh(()=>({scope,async readSources(){
    return [{id:version,name:'source.txt',text:version,characters:version.length,sha256:'0'.repeat(64)}];
  }}),{
    async refreshIndex(_scope,sources){
      const value=sources[0].id;
      calls.push('start:'+value);
      if(value==='before'){firstPort.resolve();await releaseFirst.promise;}
      calls.push('end:'+value);
    },
    async clearIndex(){assert.fail('The cancelled write is replaced by a fresh scan');},
  });
  const initial=refresh.refresh();
  await firstPort.promise;
  version='after';
  const next=refresh.refresh('filesystem-change');
  const another=refresh.refresh('filesystem-change');
  assert.deepEqual(calls,['start:before']);
  releaseFirst.resolve();
  await Promise.all([initial,next,another]);
  assert.deepEqual(calls,['start:before','end:before','start:after','end:after']);
});
