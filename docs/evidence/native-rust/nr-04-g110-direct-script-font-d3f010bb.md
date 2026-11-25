# NR-04 G110 직접 첨자와 저장 글꼴 이동

기준 `d3f010bb9f76dc93f688b58f5f7dba073d92ffb9`. 레거시 `1ec650592:apps/editor/src/shortcuts/keymap.ts`와 `character-cycle.ts`에서 `Alt+Shift+P/S` 위·아래 첨자, `Alt+Shift+F/G` 다음·이전 글꼴을 확인했다. 같은 첨자를 다시 누르면 보통으로 돌아간다. 기존 `Ctrl+Alt+A` 순환과 크기 키, `Ctrl+T` 새 탭, `Ctrl+Shift+F/G` 문단 측정, `Ctrl+P` 인쇄 및 수동 글꼴 메뉴를 유지한다. 자동 반복은 직접 첨자 및 글꼴 이동을 추가로 실행하지 않는다.

글꼴 이동은 한 문단의 동일 글자 모양 선택 중 한글 완성형 또는 ASCII 라틴 문자·숫자(공백 허용)에서 슬롯 하나를 확정한다. 문서에 저장된 해당 슬롯의 이름 있는 선언 ID를 문서 순서로 순환하며 다른 슬롯은 보존한다. 첫 항목과 마지막 항목은 서로 이어진다. 현재 선언이 목록에 없거나 이름이 비어 있으면 편집하지 않는다. 이름이 같아도 ID가 다른 선언은 문서의 별도 리소스로 취급한다. 설치 글꼴과 사용자 최근·대표 글꼴 설정에는 접근하지 않는다. 혼합 문자권·셀·특수 영역과 그 외 문자권의 자동 슬롯 결정은 이번 범위 밖이다.

붙여넣기 구분. 레거시의 `Ctrl+Alt+V`는 `edit:paste-special`에서 텍스트만 입력하는 `PlainTextDialog`를 열었다. 이 기준의 네이티브 `window.rs`는 `VK_V`가 Control 조건의 일반 `ClipboardCommand::Paste` 분기로 들어가며 Alt를 그 분기에서 검사하지 않는다. 일반 편집 메뉴의 붙여넣기와 기존 HTML 지원 경계가 있다. 텍스트만 고르는 별도 대화상자와 `Ctrl+Alt+V` 문맥·충돌 교정은 후속 범위다. 이 후보는 클립보드나 관련 키 경로를 수정하지 않는다.

작업트리의 기존 Windows GNU 오프라인 캐시와 `build/list-agent/prepare.ps1`, `types.ps1`, `link.ps1`, `run-g110-direct-font.ps1`을 사용한다. 정확 Win32 표적은 `window::window_body_size::tests::g110_body_size_keys_repeat_and_save_in_both_formats`다. 선언 일치 실패와 한글·라틴 혼합 거절의 별도 표적은 `preview::body_size::tests::font_cycle_wraps_and_requires_the_current_declaration`이다. 원시 로그는 `build/list-agent/G110-DirectFont-Win32/run.log`, `G110-DirectFont-FontCatalog/run.log`, `G110-DirectFont-G021/run.log`, `normal.log`, `r10.log`, `link.log`에 남긴다.

최종 준비·일반 앱/R10 타입·링크·격리 하니스 종료 0. Win32 표적 2.12초에서 두 형식의 실제 HWND로 직접 위·아래 및 해제, 기존 첨자 순환과 크기 한계, 한글 글꼴 첫→마지막→첫 선언, 한 번 Undo를 재열기로 확인했다. 선택·글꼴 선언 목록·다른 슬롯·이웃·원본·크기·밑줄·스타일 링크가 유지됐다. 모달·합성 TSF 조합의 무변경과 자동 반복 차단을 확인했다. 별도 단위 표적은 일치하지 않거나 이름 없는 선언 거절과 라틴 슬롯 판정을 확인했다. G021·메뉴·수동 글꼴·기존 로컬 승인 회귀 통과. 라틴 슬롯 실제 HWND 이동, 손상 선언 실파일, 물리 IME·키보드 배열, 정규 설치, 한글 2024 직접 비교는 미실행이다.
