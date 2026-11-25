# NR-04 G110 본문 글자 크기 반복

기준 `56bea0ae6c3ef4f642f26af45019c3206baa46f5`. 레거시 G110은 브라우저에서 크기 반복·첨자 순환·글꼴 이동까지 기록했다. 삭제 전 `1ec650592:apps/editor/src/shortcuts/keymap.ts`에는 `Alt+Shift+E`·`Ctrl+]`(증가), `Alt+Shift+R`·`Ctrl+[`(감소), `Ctrl+Alt+A`(첨자 순환), `Alt+Shift+P/S`(위·아래), `Alt+Shift+F/G`(다음·이전 글꼴)가 있다. 같은 개정의 `apps/editor/scripts/verify-basic-shortcut-navigation.mjs`는 `Ctrl+]` 반복 두 입력으로 200/100pt 증가를 검증한다. 이 후보는 크기 네 키를 추가한다. 현재 Win32의 `Ctrl+T` 새 탭, `Ctrl+Shift+E` PDF 내보내기, `Ctrl+Shift+R` AI 선택 요청, `Ctrl++/-` 표시 배율 및 G021 문단 조절은 기존 매핑을 유지한다. 기존 수동 언어별 글꼴 메뉴는 제공되며 글꼴 순환과 첨자 키는 이번 후보에서 추가하지 않았다.

크기는 일반 본문 한 문단의 비어 있지 않은 동일 글자 모양 선택에서 1pt씩 움직인다. 크기 포트의 허용 범위는 1–200pt이며 한계 재입력에는 리비전과 이력 변화가 없다. 매 키다운 및 자동 반복 메시지마다 한 편집을 기록한다. 공통 G021 보호 경로로 모달·TSF 조합·쓰기 잠금·대기 입력 및 탭/대상 변경을 검사한다. 기존 rhwp-wrap 크기 포트는 지정한 기본 크기 외의 전체 문자 모양과 범위 밖 문자 모양 ID를 검증한다. rhwp 원본과 OS 입력 설정은 바꾸지 않았다.

고정 엔진 및 기존 Windows GNU 오프라인 캐시에서 `build/list-agent/prepare.ps1`, `types.ps1`, `link.ps1`, `run-g110-body-size.ps1`을 사용한다. 정확 표적 `window::window_body_size::tests::g110_body_size_keys_repeat_and_save_in_both_formats`는 합성 HWP·HWPX를 격리 HWND에 열고 실제 메시지 디스패치를 호출한다. 로그는 `build/list-agent/G110-BodySize-Win32/run.log`, `G110-BodySize-Menus/run.log`, `normal.log`, `r10.log`, `wrapper.log`, `link.log`에 있다.

최종 `prepare.ps1`, `types.ps1`, `link.ps1`, `run-g110-body-size.ps1` 종료 0. 일반 앱과 R10 타입 검사, Win32 G110·G021 및 메뉴, 수동 글꼴, A012/A014 표적이 통과했다. G110은 두 형식의 역선택 한글·보조 평면 문자에 네 키와 자동 반복, 200pt 상한, 모달·합성 TSF 조합·빈 선택·혼합 모양 거절을 확인했다. 재열기와 마지막 입력 한 번 Undo/Redo, 이웃 문단·범위 밖 모양·글꼴·밑줄·원본 바이트를 대조했다. 최초에는 상한 합성 원본과 저장 사본의 이름이 겹쳐 하니스가 멈췄으며 별도 이름으로 수정했다. 1pt 하한의 실제 HWND 사례, 물리 두벌식·키보드 배열, 정규 설치, 한글 2024 직접 비교, R10 런타임은 미실행이다.
