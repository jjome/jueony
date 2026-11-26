# R12 편집 메뉴 팝업 준비 분리

기준 `db3984cd9908f228e039fb2595de873d29704f3e`. `window.rs`의 `WM_INITMENUPOPUP` 분기는 최근 문서 팝업부터 처리한다. 편집 팝업에서 창 코드는 프리뷰 빌림, 파일 대화상자 및 TSF 조합 상태를 확인한다. 기존 `document_menu.rs`는 편집 팝업 HWND/HMENU 대응과 각 메뉴 항목의 Win32 활성화 처리를 소유한다.

대상 확인과 메뉴 활성 조건은 기존 순서대로 이동했다. Calc의 파일 보호 확인은 유효한 계산 셀에 대해서만 지연 실행한다. 최근 문서 팝업의 핸들·시스템 메뉴 플래그 확인, 명령 라우팅, 1846, 본문 키, 매크로 관련 소스는 그대로 유지했다.

Windows GNU Rust 1.93.1과 256패치 준비 엔진 `2d33cc40da36477e`를 사용했다. `build/r12-edit-popup/check.ps1`의 기본 앱/일반 바이너리 metadata와 격리 기능 앱/시험 바이너리 metadata는 모두 종료 0이다. 소스 검사 `git diff --check`도 통과했다. #16의 `8db0b589362496b9eae97a7b0ee965a94c011db1` 빌드 receipt를 확인하고 Win32 표적용 단일 링크를 시작했다.

검사 및 재실행 스크립트는 `build/r12-edit-popup/`에 있다.

단일 링크 시작 시 가용 메모리는 4,660,736 KiB였다. 실제 격리 HWND 표적 셋이 각각 1건 통과, 0건 실패, 종료 코드 0이었다.

- `Calc-run.log`는 `native_g122_calculation_menu_formats_and_late_source_guard`를 명시적 `--ignored`로 실행했다. HWP/HWPX의 편집 팝업 Calc 활성 조건, 읽기 전용 및 바뀐 원본·범위 거절, 성공·재열기·Undo를 대조했다.
- `Recent-run.log`는 `native_document_view_restores_only_for_the_bound_file_and_workspace` 안의 실제 최근 문서 팝업 갱신을 포함한다.
- `Style-run.log`는 `native_character_style_menu_round_trips_body_and_nested_reverse_ranges`로 본문·셀의 스타일 메뉴 활성 및 범위 보호를 대조한다.
