# NR-23 N039 · 두 줄 기록 가져오기에서 검토한 파일 유지

기준 `2bb4835e35dc967dd46975e2cc9a060a47b8b53a`. 기존 v2 가져오기는 미리보기와 승인 사이에 같은 JSON 바이트를 가진 다른 파일로 교체해도 SHA-256이 같으면 게시했다. HWP·HWPX용 교환 레코드 각각에서 원본을 이름 변경해 보존한 뒤 바이트가 같은 새 파일을 원래 경로에 만들어 이 조건을 구성했다.

이제 미리보기는 기존 Windows 파일 식별자와 SHA-256을 메모리에 보관한다. 승인 뒤 동일 파일을 열어 식별자와 바이트를 확인하고 게시가 끝날 때까지 쓰기·삭제 공유를 허용하지 않는다. 다른 파일로 교체한 뒤의 가져오기는 실패하며 대상 업무 기록의 스냅샷과 교환 파일 바이트가 그대로다. 원래 파일을 복구하면 기존 정상 경로로 가져올 수 있다. 파일 ID는 JSON에 기록하지 않으며 기존 v1/v2 형식과 일반 기록 파일은 유지한다. 공유 창·메뉴 및 엔진 변경은 없다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-import-2bb4835e'
& "$out/lib-tests.exe" macro_store::tests --test-threads=1
& "$out/lib-tests.exe" recorded_edit_rolls_back_post_paste_validation_error --test-threads=1
~~~

기존 오프라인 Windows GNU 256패치 캐시로 라이브러리 표적만 빌드했다. 저장 시험 17건과 활성 편집 원복 시험 1건이 통과했다. Windows junction 권한이 필요한 저장 시험 1건은 제외했다. 로그는 위 경로의 `run.log`, `rollback.log`다. 이번에는 실제 취소·닫기·탭 전환 UI를 조작하지 않았다.
