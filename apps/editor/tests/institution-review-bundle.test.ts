import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import test from 'node:test';
import {strFromU8,strToU8,unzipSync,zipSync} from 'fflate';
import {archiveInstitutionReviewBundle,createInstitutionReviewBundle,readInstitutionReviewBundle,verifyInstitutionReviewBundle} from '../src/adapters/files/institution-review-bundle.ts';

test('a review archive stores only the selected document and attachments with verifiable original byte digests',async()=>{
 const document={name:'검토 공문.hwpx',bytes:new Uint8Array([5,6,7])};
 const attachments=[new File(['보존할 내용'],'현황.txt')];
 const result=await createInstitutionReviewBundle(document,attachments,'첨부 확인');
 const files=unzipSync(result.archive),manifest=JSON.parse(strFromU8(files['검토 기록.json']));
 assert.deepEqual(Object.keys(files).sort(),['검토 기록.json','본문/검토 공문.hwpx','붙임/현황.txt'].sort());
 assert.equal(manifest.status,'draft');
 assert.equal(manifest.notes,'첨부 확인');
 assert.deepEqual(files[manifest.document.path],document.bytes);
 for(const entry of [manifest.document,...manifest.attachments]){
  assert.equal(entry.sha256,createHash('sha256').update(files[entry.path]).digest('hex'));
  assert.equal(entry.bytes,files[entry.path].length);
 }
 const verified=await verifyInstitutionReviewBundle(result.archive);
 assert.deepEqual(verified,{document:manifest.document,attachments:manifest.attachments,notes:'첨부 확인',
  sha256:createHash('sha256').update(result.archive).digest('hex')});
 const storedName=`검토-${verified.sha256}.zip`;
 const opened=await readInstitutionReviewBundle(result.archive,undefined,storedName);
 assert.deepEqual(opened.documentBytes,document.bytes);
 assert.equal(opened.review.notes,'첨부 확인');
 assert.equal((await verifyInstitutionReviewBundle(result.archive,undefined,storedName)).fileNameDigestVerified,true);
 const replacedMemo=zipSync({...files,'검토 기록.json':strToU8(JSON.stringify({...manifest,notes:'바뀐 메모'}))});
 assert.equal((await verifyInstitutionReviewBundle(replacedMemo)).notes,'바뀐 메모');
 await assert.rejects(verifyInstitutionReviewBundle(replacedMemo,undefined,storedName),/보관 파일명의 SHA-256/);
 await assert.rejects(createInstitutionReviewBundle(document,[new File(['a'],'../escape.txt')],''),/파일 이름/u);
 await assert.rejects(createInstitutionReviewBundle(document,[new File(['a'],'자료.txt'),new File(['b'],'자료.TXT')],''),/이름이 같은/u);
 await assert.rejects(createInstitutionReviewBundle(document,attachments,'',AbortSignal.abort()),/aborted/iu);
});

test('review archive inspection identifies missing, altered, repeated and unrecorded files and accepts empty attachments',async()=>{
 const result=await createInstitutionReviewBundle({name:'검토.hwp',bytes:new Uint8Array([1,2,3])},[new File(['abc'],'자료.txt'),new File([],'빈 파일.txt')],'검토');
 const original=unzipSync(result.archive),record=JSON.parse(strFromU8(original['검토 기록.json']));
 assert.equal((await verifyInstitutionReviewBundle(result.archive)).attachments[1].bytes,0);
 const tampered={...original,'붙임/자료.txt':strToU8('xyz')};
 await assert.rejects(verifyInstitutionReviewBundle(zipSync(tampered)),/일치하지 않습니다.*자료.txt/);
 const missing={...original};delete missing['붙임/자료.txt'];
 await assert.rejects(verifyInstitutionReviewBundle(zipSync(missing)),/목록/);
 await assert.rejects(verifyInstitutionReviewBundle(zipSync({...original,'붙임/다른 자료':new Uint8Array()})),/목록/);
 const duplicate={...record,attachments:[record.attachments[0],record.attachments[0]]};
 await assert.rejects(verifyInstitutionReviewBundle(zipSync({...original,'검토 기록.json':strToU8(JSON.stringify(duplicate))})),/목록/);
 await assert.rejects(verifyInstitutionReviewBundle(zipSync({...original,'붙임/자료.TXT':strToU8('abc')})),/중복/);
 await assert.rejects(verifyInstitutionReviewBundle(result.archive,AbortSignal.abort()),/aborted/iu);
});

test('folder archiving preserves the empty destination after a failed write and retries once the name is available',async()=>{
 const {archive}=await createInstitutionReviewBundle({name:'사본.hwpx',bytes:new Uint8Array([1,2])},[],'');
 let stored:Uint8Array|undefined,fail=true,writes=0,removals=0,aborts=0;
 const handle={async getFile(){return new File([new Uint8Array(stored!)],'보관.zip');},
  async isSameEntry(other:unknown){return other===handle;},async createWritable(){let pending:Uint8Array;
   return {async write(bytes:Uint8Array){writes++;pending=new Uint8Array(bytes);if(fail)throw Error('쓰기 실패');},
    async close(){stored=pending;},async abort(){aborts++;}};}};
 const directory={async getFileHandle(_name:string,options?:{create?:boolean}){
  if(!stored&&!options?.create)throw new DOMException('missing','NotFoundError');stored??=new Uint8Array();return handle;
 },async removeEntry(){removals++;stored=undefined;}} as unknown as FileSystemDirectoryHandle;
 await assert.rejects(archiveInstitutionReviewBundle(directory,archive),/쓰기 실패/);
 assert.equal(removals,0);assert.equal(aborts,1);assert.deepEqual(stored,new Uint8Array());
 await assert.rejects(archiveInstitutionReviewBundle(directory,archive),/같은 이름 파일/);
 stored=undefined;fail=false;
 const result=await archiveInstitutionReviewBundle(directory,archive);
 assert.equal(result.name,`검토-${createHash('sha256').update(archive).digest('hex')}.zip`);
 assert.equal(result.created,true);assert.deepEqual(stored,archive);
 assert.equal((await archiveInstitutionReviewBundle(directory,archive)).created,false);assert.equal(writes,2);
 stored=new Uint8Array([3,4]);await assert.rejects(archiveInstitutionReviewBundle(directory,archive),/같은 이름 파일/);
 assert.deepEqual(stored,new Uint8Array([3,4]));assert.equal(writes,2);
});

test('cancelling a staged archive does not remove an empty entry created by a different writer',async()=>{
 const {archive}=await createInstitutionReviewBundle({name:'검토 사본.hwp',bytes:new Uint8Array([3,5])},[],'저장 확인');
 const abort=new AbortController();
 const externalEntry=new Uint8Array();
 let current:Uint8Array|undefined,aborts=0,commits=0;
 const handle={async getFile(){return new File([new Uint8Array(current!)],'검토.zip');},
  async isSameEntry(other:unknown){return other===handle;},
  async createWritable(){return {async write(){abort.abort();},async close(){commits++;},async abort(){aborts++;}};}};
 const directory={async getFileHandle(_name:string,options?:{create?:boolean}){
  if(!current&&!options?.create)throw new DOMException('missing','NotFoundError');
  current??=externalEntry;
  return handle;
 },async removeEntry(){current=undefined;}} as unknown as FileSystemDirectoryHandle;

 await assert.rejects(archiveInstitutionReviewBundle(directory,archive,abort.signal),{name:'AbortError'});
 assert.equal(current,externalEntry);
 assert.equal(commits,0);
 assert.equal(aborts,1);
});
