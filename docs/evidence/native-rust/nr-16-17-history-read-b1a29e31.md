# NR-16/17 실제 Git 버전 조회와 이력 창

기준 제품 `b1a29e311ecf29f61d0a6b0fee7ffbc1477efb60`, 독립 모달 적용 `7baa4cf6`. 제품 `WorkspaceHistory::open_existing`은 업무 저장소가 없을 때 `None`을 반환하며 조회 과정에서 디렉터리나 잠금 파일을 만들지 않는다. `versions(document, format)`와 `read_version(document, format, id)`는 제품 `DocumentFormat`을 받아 동일 업무의 Git 이력으로 연결된다.

좌측 패널은 `workspace_dialog::document_history::choose_workspace_version(owner, store, workspace, document, format, document_is_current)`를 호출한다. `document`는 호출자가 이미 검증한 문서 ID다. 확인하면 호출자가 현재 탭의 문서 ID와 형식을 재검사하고, 함수가 최신 업무 스냅샷을 읽어 활성 업무를 확인한 후 선택한 Git ID의 바이트를 조회한다. 업무·탭 변경이나 삭제·교체된 ID는 `ChooseError::Stale`이다. 저장소 오류는 `Read`이고 취소는 탭 재검사와 Git 바이트 조회를 생략한다. 이 함수의 결과는 선택된 바이트이며 복원이나 디스크 쓰기를 지시하지 않는다.

Win32 표적 `modal_selects_actual_git_hwp_and_hwpx`는 엔진이 생성하고 제품 저장 경로가 실제 Git에 기록한 합성 HWP·HWPX를 각각 모달에서 선택한다. 선택 바이트와 디스크 원본의 일치, 동일 버전명의 형식 분리, 탭 변경과 별도 저장소 핸들의 활성 업무 변경, 확인 뒤 합성 Git ref 삭제, 취소, 원본 파일 바이트 보존을 검사한다. 정규 편집기 바이너리 대신 동일 모달 소스와 실제 제품 라이브러리를 링크한 경량 독립 하니스에서 실행했다.

기존 Windows GNU 1.93.1 오프라인 캐시를 읽기 전용 재사용했다. 지정 worktree의 `build/rhwp-wrap/nr16-history-read-b1a29e31`에서 `library.ps1`과 `harness.ps1`로 재현한다. 별도 데스크톱 생성이 허용된 셸에서 `TEMP`와 `TMP`를 그 폴더의 `profiles`에 설정하고 `harness.exe --nocapture --test-threads=1`을 실행한다. 실행 로그는 `isolated-git-hwnd.log`다.
`library-test.ps1`로 실제 제품 라이브러리의 `document_history::tests::native_workspace_history`도 1건 통과했다. 이력이 없는 프로필의 무생성 조회 및 같은 버전 ID의 다른 업무·문서·형식 거절을 확인했다. 로그는 `library-test.log`다.
