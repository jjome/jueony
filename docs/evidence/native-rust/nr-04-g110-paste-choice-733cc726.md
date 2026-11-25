# NR-04 G110 텍스트 골라 붙이기

기준 `733cc726d429e612281b665f09aafc61e49641af`. 레거시 `1ec650592:apps/editor/src/shortcuts/keymap.ts`의 `Ctrl+Alt+V`는 `edit:paste-special`에서 `PlainTextDialog`를 열었다. 네이티브에서는 같은 키로 확인·수정할 수 있는 Unicode 텍스트 창을 연다. 제품은 Unicode 클립보드 형식만 읽고, HTML이나 개체를 선택하는 경로는 기존 일반 붙여넣기에 둔다. 오른쪽 Alt/AltGr과 Shift 조합은 새 명령이 가로채지 않으며 Alt가 눌린 V는 일반 붙여넣기로 떨어지지 않는다. 새 메뉴 ID는 없다.

한 문단의 일반 본문 캐럿 또는 선택과 최대 4096 UTF-16 단위의 일반 텍스트를 기존 단일 편집 붙여넣기 포트로 연결한다. 여러 줄 입력은 같은 포트로 삽입할 수 있다. 여러 문단 선택, 셀·블록·특수 영역은 이번 범위 밖이다. 확인 전후 에디터·탭·업무·리비전·선택과 원본 파일, 기존 G021 모달·TSF 보호를 대조한다. 제작 소스와 사용자 설정은 변경하지 않았다.

재현은 기존 고정 엔진 및 오프라인 Windows GNU 캐시에서 `build/list-agent/prepare.ps1`, `types.ps1`, `link.ps1`, `run-g110-paste-choice.ps1`로 실행한다. 정확 표적은 `window::window_paste_choice::tests::g110_paste_choice_uses_only_synthetic_unicode_and_revalidates_target`다. 격리 HWND, 폐기 프로필, 합성 Unicode 주입과 기존 테스트용 일반 붙여넣기 값을 쓴다. 실제 OS 클립보드는 열지 않는다. 로그는 `build/list-agent/G110-PasteChoice-Win32/run.log`, `G110-PasteChoice-G021/run.log`, `normal.log`, `r10.log`, `link.log`에 남긴다.

최종 준비·일반 앱/R10 타입·링크·격리 실행 종료 0. Win32 2.41초 표적에서 HWP·HWPX 각각 취소, 모달 중 다른 선택·탭·원본, AltGr, 합성 TSF 조합, 모달 잠금, 반복, 한 줄·여러 줄 승인 및 일반 Ctrl+V를 확인했다. 성공 시 재열기·한 번 Undo 및 이웃 유지, 실패 시 무변경과 원본을 대조했다. G021·메뉴·수동 글꼴·선언 및 로컬 승인 회귀도 통과했다. 실제 OS 클립보드 입출력, 물리 IME/AltGr과 한글 2024 비교, 정규 설치 패키지는 미실행이다.
