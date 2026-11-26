# NR-14 / N021 본문 미주 End와 Shift+Home

기준 `9742ce727d5e4d9b1bddaf76f2a86d8f37e3b523`, ref `refs/heads/codex/n021-endnote-keys-9742ce727`. [각주 Home 선행 검수](nr-16-n021-footnote-home-c404ff8e0.md)에서 사용한 격리 HWND 및 미주 모달의 단일 행 EDIT를 재사용한다.

합성 양형식의 본문 미주 표지에서 기존 편집 메뉴로 들어간다. EDIT에 실제 포커스가 있을 때 End는 ACP 0에서 UTF-16 끝으로, Shift+Home은 보조 평면 문자 바로 뒤의 ACP에서 0으로 역방향 선택한다. 선택을 취소한 뒤 다시 열어 같은 키로 범위를 선택한다. `WM_CHAR`로 자동 번호와 겹치는 변경을 시도하고, 같은 선택에서 첫 문자 경계를 보존하는 입력을 별도 승인한다. 원본 파일, 현재 탭, 본문 캐럿, 대상/다른 주석 소유자, 저장 사본의 본문과 이웃 주석, 한 Undo를 비교한다.

`build/n021-endnote-keys/{build,run}.ps1`에서 256패치 준비 엔진 `2d33cc40da36477e`와 오프라인 Windows GNU 캐시를 사용한다. 실제 데스크톱은 격리하고 테스트마다 폐기 프로필을 쓴다. 물리 키보드·IME, 한글 독립 앱, 여러 문단과 셀/중첩 영역은 별도 범위다.

## 최초 실행

- `build/n021-endnote-keys/build.ps1` 단일 GUI 링크 종료 0. 바이너리 SHA256 `E06324E72E77154720B110237BB48879D8C61D8B4BEF7AA0F8C59FCE124198F2`.
- `n021_endnote_end_and_shift_home_edit_in_both_formats` 종료 101. HWP에서 End, Shift+Home 역선택, 취소와 본문 복귀를 확인했다. 선택 전체를 글자 하나로 교체하면 리비전이 0으로 남아 최초 시험이 중단됐다. 이 실행에서 새 HWPX 경로와 사본·Undo는 미실행이다.
- 기존 `native_body_endnote_modal_restores_owner_and_caret_in_both_formats`, `footnote_view_win32_preserves_directed_selection_and_caret_after_restart`는 같은 바이너리에서 각 종료 0. 원시 로그는 `build/n021-endnote-keys`의 표적별 파일과 `final-build.log`에 있다.
- 래퍼는 자동 번호의 논리 위치보다 뒤에서 시작하는 변경만 허용한다. 보완 표적은 선택의 첫 글자부터 달라져 거절되는 경우와 첫 글자를 그대로 재입력해 실제 변경이 번호 뒤에서 시작하는 경우를 분리한다.
- 보완 코드의 `rustc --test --emit=metadata`는 종료 0이다. 첫 링크의 실행 결과와 구분하며, 보완 코드의 양형식 실행은 별도 링크 뒤 판정한다.
