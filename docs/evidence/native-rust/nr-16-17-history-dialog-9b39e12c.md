# NR-16/17 현재 문서 버전 선택 창

기준 제품 `9b39e12c`. 읽기 계약은 08번 후보 `9b624443`의 `WorkspaceHistory::versions(document, format)`와 `read_version(document, format, &id)`를 참조했다. 후보 의존성은 이 브랜치에 포함하지 않았다.

좌측 패널 호출점은 `crate::workspace_dialog::document_history::choose_version(owner, &rows, read_current)`이다. 호출자는 현재 업무, 문서 키, 형식을 캡처하여 조회 순서대로 `VersionRow { id, name, saved_at_ms }`를 만든다. UTC 저장 시각이 없는 구형 행도 표시한다. 확인하면 대화상자가 닫힌 뒤 선택한 행의 불투명 ID를 한 번 넘긴다. 호출자는 현재 업무·문서·형식을 다시 확인하고, 일치할 때만 같은 스코프의 `read_version`을 호출한다. 변경된 스코프나 삭제·교체된 ID는 `Ok(None)`으로 공급하면 `ChooseError::Stale`이 된다. 조회 오류는 `ChooseError::Read`다. 취소는 조회 없이 `Ok(None)`을 반환한다. 반환된 값은 호출자가 읽기 전용 표시나 별도 확인 절차에 전달할 수 있다.

Windows GNU 오프라인 기존 캐시에서 앱 테스트 대상 메타데이터 검사를 완료했다. 독립 Win32 데스크톱의 경량 하니스 3건이 통과했다. 실제 모달의 두 동명 행에서 HWP와 HWPX를 각각 선택해 다른 ID가 전달되고, 두 행의 상태 변경과 취소가 올바르게 처리됨을 확인했다. HWP/HWPX는 합성 버전 ID의 형식 태그로 사용했다. 저장소 로딩과 버전 파일 파싱은 이 범위에서 실행하지 않았다.

재현 스크립트와 로그는 지정 worktree의 `build/rhwp-wrap/nr16-history-dialog-9b39e12c`에 있다. `check.ps1`은 메타데이터만 생성하고, `harness.ps1`은 제품 대화상자 소스와 기존 Win32 템플릿 헬퍼를 사용하는 독립 실행 파일을 만든다. 별도 데스크톱 생성이 가능한 셸에서 `harness.exe --nocapture --test-threads=1`을 실행하면 된다. 로그는 `typecheck.log`, `harness-build.log`, `isolated-hwnd.log`다.
