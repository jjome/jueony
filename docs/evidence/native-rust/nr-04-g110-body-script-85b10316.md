# NR-04 G110 본문 첨자 순환

기준 `85b10316cad4eeb5bcd1b0609d5073307c1fc73e`. 레거시 `1ec650592:apps/editor/src/shortcuts/keymap.ts` 및 `character-cycle.ts`에서 `Ctrl+Alt+A`의 보통 → 위 첨자 → 아래 첨자 → 보통을 확인했다. 같은 기준의 직접 첨자는 `Alt+Shift+P/S`, 글꼴 이동은 `Alt+Shift+F/G`이며 레거시 글꼴 경로는 현재 언어와 도구 모음 글꼴 순서를 따른다. 네이티브 수동 메뉴는 언어별 선언을 명시적으로 선택한다. 본 후보는 순환만 추가하며 직접 첨자 키와 언어별 글꼴 이동은 후속 범위다. 기존 `Ctrl+T` 새 탭, `Ctrl+Shift+G` 문단 여백, `Ctrl+P` 인쇄와 G110 크기의 네 키는 유지한다.

기존 `rhwp-wrap` 문자 편집 포트로 두 플래그를 함께 지정하고 전체 기존 문자 모양과 선택 밖의 참조를 대조한다. 두 첨자가 동시에 켜진 상태는 거절한다. 한 문단에서 동일 글자 모양을 공유하는 비어 있지 않은 본문 역선택을 포함하며 셀·특수 영역·혼합 모양은 지원 범위 밖이다. 키다운 한 번을 이력 한 단계로 기록하고 누르고 있는 키의 반복은 무시한다. 오른쪽 Alt/AltGr은 순환 키로 가로채지 않는다. G021과 같은 모달·TSF·잠금·탭 및 대상 확인을 사용한다. 고정 rhwp 원본이나 사용자 입력 설정을 수정하지 않았다.

기존 고정 엔진·오프라인 Windows GNU 캐시로 `build/list-agent/prepare.ps1`, `types.ps1`, `link.ps1`, `run-g110-body-script.ps1`을 실행한다. Win32 표적 `window::window_body_size::tests::g110_body_size_keys_repeat_and_save_in_both_formats`가 양형식과 크기 1pt 하한을 함께 검증한다. 로그는 `build/list-agent/G110-BodyScript-Win32/run.log`, `G110-BodyScript-G021/run.log`, `normal.log`, `r10.log`, `wrapper.log`, `link.log`에 있다.

최종 준비·정규 앱/R10 타입·링크 및 격리 하니스 종료 0. G110의 실제 HWND 표적 1.37초에서 HWP/HWPX 모두 한글과 보조 평면 문자의 보통·위·아래 첨자를 재열었다. 선택 방향, 한 번 Undo/Redo, 범위 밖·이웃·크기·글꼴·밑줄·스타일 링크와 원본 바이트가 일치했다. 반복, AltGr 매핑, 빈/혼합 선택, 모달·합성 TSF 조합의 무변경과 1pt 및 200pt 상하한을 확인했다. G021, 수동 글꼴, 메뉴 및 로컬 승인 표적도 통과했다. 물리 IME·키 배열 및 한글 직접 비교, 정규 설치, R10 런타임은 미실행이다.
