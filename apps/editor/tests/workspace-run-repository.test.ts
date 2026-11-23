import assert from 'node:assert/strict';
import test from 'node:test';
import {initialState, type Run} from '../src/adapters/storage/legacy-records.ts';
import {workspaceRunRepository} from '../src/adapters/storage/workspace-run-repository.ts';
import {recordWorkspaceAgentRun} from '../src/composition/workspace-agent-run.ts';

test('run history shares the current state and validates the requested workspace and chat',()=>{
  const old:Run={id:'old',workspaceId:'one',chatId:'chat-one',documentId:'first',status:'completed',sources:[],createdAt:1};
  const foreign:Run={...old,id:'foreign',workspaceId:'two',chatId:'chat-two'};
  let state=initialState();
  const history=workspaceRunRepository(()=>state);
  state={...state,activeWorkspaceId:'one',workspaces:[
    {id:'one',name:'업무 하나',activeChatId:'chat-one'},
    {id:'two',name:'업무 둘',activeChatId:'chat-two'},
  ],chats:[
    {id:'chat-one',workspaceId:'one',title:'채팅 하나',messages:[]},
    {id:'chat-two',workspaceId:'two',title:'채팅 둘',messages:[]},
  ],runs:[old,foreign]};

  assert.deepEqual(history.list(old),[old]);
  assert.throws(()=>history.list({workspaceId:'one',chatId:'chat-two'}));
  assert.throws(()=>history.append({...foreign,id:'bad',workspaceId:'one'}));
  assert.throws(()=>history.append({...old}),/이미 있습니다/u);

  const next:Run={...old,id:'new',status:'preparing_context',createdAt:2};
  history.append(next);
  next.status='completed';
  assert.deepEqual(history.list(old),[old,next]);
  assert.deepEqual(state.runs,[old,foreign,next]);
  assert.equal(structuredClone(state).runs[2].status,'completed');
});

test('an unapplied checkpoint after a successful edit keeps its receipt and records a recovery warning',async()=>{
 const run:Run={id:'r',workspaceId:'w',chatId:'c',documentId:'d',status:'applying',sources:[],createdAt:1};
 const receipt={runId:run.id,beforeRevision:'a',afterRevision:'b',before:'원문',after:'수정',operationCount:1};
 const messages:string[]=[];
 await recordWorkspaceAgentRun({run,signal:new AbortController().signal,
  execute:async()=>({message:'수정 완료',sourceIds:['origin'],windowed:true,receipt,captureMacro(){throw Error('unsupported');}}),
  appendReply:text=>messages.push(text),checkpoint:async id=>{assert.equal(id,'d');return false;},
  completed:assert.fail,failed:assert.fail,recoveryFailed:text=>assert.equal(text,run.error)});
 assert.equal(run.status,'completed');assert.equal(run.receipt,receipt);assert.deepEqual(run.usedSourceIds,['origin']);
 assert.match(messages[0],/1개 명령.*\n장문 조회/);assert.match(messages[1],/로컬 복구본 저장에 실패/);
});

test('a partial apply outranks a simultaneous cancellation and never emits a successful checkpoint',async()=>{
 const run:Run={id:'r',workspaceId:'w',chatId:'c',documentId:'d',status:'applying',sources:[],createdAt:1};
 const messages:string[]=[];
 await recordWorkspaceAgentRun({run,signal:AbortSignal.abort(),
  execute:async()=>{throw Object.assign(Error('일부 적용됨'),{name:'PartialApplyError'});},
  appendReply:text=>messages.push(text),checkpoint:assert.fail,completed:assert.fail,
  failed:message=>assert.equal(message,'일부 적용됨'),recoveryFailed:assert.fail});
 assert.equal(run.status,'failed_partial');assert.deepEqual(messages,['일부 적용됨']);
});

test('a new tab opened before draft cancellation or failure is recorded as partial without retry',async()=>{
 for(const error of [new DOMException('cancelled','AbortError'), Error('합성 초안 적용 실패')]){
  const run:Run={id:'r',workspaceId:'w',chatId:'c',documentId:'previous',status:'applying',sources:[],createdAt:1};
  const messages:string[]=[];
  let attempts=0;
  await recordWorkspaceAgentRun({run,signal:AbortSignal.abort(),
   execute:async()=>{attempts++;run.documentId='new-tab';throw error;},
   appendReply:text=>messages.push(text),checkpoint:assert.fail,completed:assert.fail,
   failed:message=>assert.equal(message,run.error),recoveryFailed:assert.fail});
  assert.equal(run.status,'failed_partial');
  assert.equal(run.documentId,'new-tab');
  assert.equal(attempts,1);
  assert.deepEqual(messages,[error.name==='AbortError'
   ?'새 문서 탭을 연 뒤 요청이 중지되었습니다. 새 탭을 확인하세요.'
   :'새 문서 탭이 열린 상태에서 요청을 완료하지 못했습니다. 합성 초안 적용 실패']);
 }
});
