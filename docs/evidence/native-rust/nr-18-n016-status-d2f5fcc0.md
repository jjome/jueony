# NR-18/N016 셀 누름틀 읽기 창의 저장 실패 안내

기준 `d2f5fcc06fff89de7f1f51759307f497cbdac312`. 이전 설치 검수에서 HWP와 HWPX 모두 `save: publish kind=PermissionDenied os=Some(5)`를 확인했다. [설치 검수 근거](nr-18-n016-installed-direction-26b3b61d.md)

같은 탭에서 읽기 창이 유효한 방향 선택을 반환하면 기존대로 현재 미리보기에 선택을 먼저 반영한다. 보기 스냅샷을 게시하다 실제 실패를 반환하면 같은 닫기 처리에서 기존 주 화면 안내 영역에 ‘누름틀 선택 위치를 저장할 수 없습니다.’를 한 번 표시한다. 바인딩·소유·지문이 바뀐 경우, 유효한 선택이 없는 경우, 이미 최신인 값이나 스냅샷 충돌은 안내를 만들지 않는다. stderr의 실제 오류 진단은 유지한다. 창의 소유, 포커스 반환과 취소·닫기 동작, 저장 파일 이름과 원자 저장 포트는 유지한다.

Windows GNU의 기존 serde/tempfile 캐시로 `build/rhwp-wrap/n016-status-d2f5fcc0/probe.ps1`을 실행했다. 실제 저장·조회·오류 처리 함수를 추출하고 폐기 폴더 초기화만 대체한 독립 표적 2건이 통과했다. 정상·충돌은 성공 상태로 흘러가고, 게시 오류 5 및 잠금 사용 중 오류는 실패 상태를 유지했다. 별도의 실제 Windows 공유 핸들로 기존 보기 파일 교체를 막았을 때 오류 5가 반환됐고 기존 파일 및 합성 원본 바이트가 유지됐다. 핸들을 닫은 뒤 원자 게시와 재조회가 성공했다. 로그 `probe.log` SHA-256 `4070ee77f22698d344cf9d957ed775307e06cd7e97e04404deadd95ce73567dd`.

통합 재현 시 오프라인 Windows Cargo `--locked --jobs 1`에서 라이브러리의 `scoped_selection_publish_failure_preserves_existing_bytes`, 앱 바이너리의 `unchanged_or_stale_selection_stays_silent_but_failed_publication_is_reportable`를 각각 실행한다. 이번에는 새 앱 바이너리를 링크하지 않았다. 변경된 실제 HWND에서 안내가 그려지고 읽기 창을 재개할 수 있는지, 양형식 설치본의 재실행은 미검증이다. 주 화면 안내 호출과 기존 읽기 창 복귀 순서는 소스에서 대조했다.
