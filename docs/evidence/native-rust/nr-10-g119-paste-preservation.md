# NR-10 G119 네이티브 붙여넣기 실패와 원문 보존

기준은 `b4ba077f`다. 네이티브 문서의 Ctrl+V와 메뉴는 Windows가 `CF_UNICODETEXT`로 제공할 수 있는 일반 텍스트를 사용한다. 서식 있는 자료가 일반 텍스트도 제공하면 텍스트만 삽입한다. 빈 클립보드는 그대로 두며, 일반 텍스트를 제공할 수 없는 형식은 기존 선택을 유지한 채 안내한다. HTML, RTF, 이미지 전용 데이터의 서식 가져오기와 레거시 G119의 임시 HTML 렌더·검토는 미이관이다. 참고 자료의 `CF_HDROP` 경로는 별도로 유지된다.

본문과 지원 셀의 읽기 한도는 종료 NUL을 포함해 UTF-16 2 MiB다. Windows 전역 메모리는 잠금·디코딩 전에 크기를 검사하며, 주입 경로도 같은 한도를 적용한다. 잘못된 문자열과 셀의 여러 문단 입력은 편집 전에 거부한다. 셀 보기, 병합 셀 선택, 그림·수식·글상자 포커스에서는 붙여넣기가 본문으로 넘어가지 않는다. 현재 선택과 버전으로 동기 처리하며, 본문 도메인은 버전과 UTF-8 범위를 확인한다. 여러 문단 편집은 기존 원자 트랜잭션을 사용한다. 편집 성공 뒤 미리보기를 갱신한다.

## Windows 검증

GNU Rust 1.93.1과 기존 준비 엔진 `51a97fdb577378f1`에서 오프라인으로 컴파일했다. 준비 매니페스트의 패치 254개 이름 및 SHA-256이 기준과 일치했다. 로그는 worktree의 `build/rhwp-wrap/paste-guard`에 있다. 실행마다 격리 프로필과 임시 폴더를 지정했다.

- `editor.exe native_paste_rejection_preserves_reverse_selection_in_body_and_cell native_reverse_body_span_paste_and_focus_loss_roundtrip_both_formats 'clipboard::tests::' --test-threads=1 --nocapture` — 8건 통과. `win32.log`. 격리 Win32에서 HWP와 HWPX 각 본문 및 직접 편집 가능한 셀의 역방향 선택으로 검사했다. 실패한 텍스트 읽기, 일반 텍스트 없는 형식, NUL, 크기 초과, 빈 데이터와 셀에서의 여러 문단에 대해 버전·텍스트·선택 앵커·캐럿·파일 바이트가 같고 미리보기 그리기가 정상이며 Undo 기록이 없음을 확인했다. 합성 Ctrl+V로 한글·보조 평면 문자 대체 후 두 형식으로 저장·재열기했고 단일 Undo로 돌아왔다. 기존 여러 문단 선택 및 포커스 상실 회귀도 통과했다. 테스트의 기존 버전 요청은 HWP/HWPX 인코딩 바이트를 보존했다.
- `wrapper.exe body_paste_rolls_back_late_validation_failure_in_both_save_formats --nocapture` — 1건 통과. `wrapper-test.log`. 문단 합치기·대체·분할 뒤의 의도된 검증 실패에서 원문과 두 형식 인코딩 바이트가 복원됐다.
- `git diff --check` — 통과.

물리 클립보드 왕복은 미실행이다. 이전 격리 스테이션에서 `CreateWindowStationW`가 `0x80070005 (ACCESS_DENIED)`로 실패했다. 이번에는 로컬 HGLOBAL, 주입 전송 자료와 격리 창만 사용했다. 외부 편집기가 제공하는 실제 HTML+Unicode 조합의 왕복에는 독립 클립보드를 가진 허가된 Windows 스테이션이 필요하다. 물리 두벌식과 한컴 편집기 호환성도 미실행이다.
