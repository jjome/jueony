# NR-11 A015 저장 문단 목록의 Agent 적용·해제

기준 커밋 `46498d8206400db33fb03f4a895b42d547b76a32`. AI 메뉴 `1684`에서 일반 본문의 한 캐럿과 기존 지원 정의를 선택한다. 번호는 로컬 목록의 기본 번호 ID와 수준, 글머리표는 로컬 목록의 문자와 ID로 표시한다. `0`은 현재 번호 또는 글머리표 참조를 해제하며 저장된 정의는 보존한다. 기존 목록 종류 사이의 직접 변환, 복합 번호·이미지 글머리표, 표·특수 영역 및 범위 선택은 지원하지 않는다. 수동 메뉴와 로컬 번호 해제 메뉴는 기존 포트를 유지한다.

전송 승인 후 고정 입력과 `change_stored_paragraph_list`의 정수 슬롯 `0`만 모델에 제공한다. 별도 편집 승인에 현재 값과 적용될 정의·수준 또는 글머리표 문자를 표시한다. 공통 승인 포트가 소유 편집기·활성 탭·업무·리비전·캐럿·원본 신원을 다시 확인하고 같은 형식 사본의 저장·재열기 검사 후 한 번만 적용한다.

격리 Windows의 고정 엔진과 기존 오프라인 Rust 캐시를 사용했다. 작업트리의 `build/list-agent/prepare.ps1`로 라이브러리를 준비하고 `types.ps1`로 일반 앱·R10 타입 검사를 실행한다. `link.ps1`로 `native-isolated-desktop-tests`와 `model-loopback-tests`가 켜진 하니스를 만든 뒤 `run-a015.ps1`로 격리 데스크톱과 폐기 프로필에서 A015, 이전 A012/A014, 메뉴 ID, 기존 로컬 승인 표적을 실행한다. A015 정확 테스트 이름은 `window::window_model_agent_test::window_agent_bookmark_test::basic_list_winhttp_test::native_openai_a015_change_stored_list`다.

일반 앱 타입 검사 종료 0. R10 타입 검사는 기준의 `SectionColumnsReview`를 R10 테스트의 `preview`가 노출하지 않아 E0425로 실패했다. 원시 로그는 `build/list-agent/normal.log`, `r10.log`, `link.log`, `A015/run.log`, `Win32/run.log`, `Menus/run.log`, `A012Local/run.log`, `A014Local/run.log`에 기록한다. 실제 공급자, 정규 설치 키트 및 한글 앱 비교는 실행하지 않았다.

최종 `link.ps1` 및 `run-a015.ps1` 종료 0. 전용 Win32 A015 표적은 8.60초에 통과했다. HWP·HWPX 각각에서 번호와 문자 글머리표를 적용·해제하여 저장된 정의와 이웃 참조·내용, 원본 바이트, 사본 재열기와 단일 Undo를 대조했다. 입력·전송·편집 승인 취소, 다른 탭·문단, 원본 교체, 임의 모델 인자를 거절했다. 기존 A012/A014 Win32, 메뉴 ID, 로컬 승인 두 표적도 통과했다. 기준 메뉴 ID 173개를 대조했으며 신규 1684는 고유하다. 최초 시험의 사본 이름 충돌은 시나리오별 사본 경로로 수정했다.
