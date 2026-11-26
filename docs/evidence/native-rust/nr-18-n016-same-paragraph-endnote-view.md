# NR-18 N016 같은 본문 문단의 두 미주 선택 복원

기준 `8af124660c35ed7529abc48a21741f1e6d49e7ce`. 공식 준비 소스는 `ccf528d99a449241`이며 고정 upstream, 준비 매니페스트와 worktree의 원시 패치 SHA-256 257개를 대조했다. 원본 작업 폴더의 매니페스트 SHA-256은 `D6DAC3BAA7E2B64CE44CFECB2E7D0C1F2A60C1C8BC2BB89E804EA3A44D2B9293`이다.

기존 동일 값 셀 누름틀 검증은 셀 소유 주소로 선택을 구분했다. 기존 본문 미주 포트는 단일 소유자를 지원했다. 셀 미주 공개 렌더 조회는 가상 문단을 정확한 셀 원본에 연결할 수 없다는 근거가 있어 이번 범위는 본문 직속으로 제한했다.

같은 본문 문단에 각각 한 문단인 평문 미주 두 개가 있고 마커가 서로 다른 경우, 기존 미주 선택 캡처와 복원을 사용한다. 혼합 각주·미주, 동일 마커, 추가 소유자와 여러 문단은 계속 거절한다. 실제 복원은 기존 저장 원본 지문·구역·문단·컨트롤·마커 바이트에 더해 현재 표시 쪽과 원래 마커의 캐럿 쪽을 대조한다. 저장 스키마 1은 그대로 읽으며 쪽 필드를 쓰지 않는다.

## 검증 표적

- `view_preferences::footnote_view::tests::same_paragraph_endnotes_restore_only_the_saved_marker_and_page`는 합성 HWP·HWPX의 동일 값 두 미주에서 역선택, 같은 값의 다른 주소·다른 쪽·다른 지문 거절, UTF-8 경계, 스키마 1 재읽기, Undo 비생성과 원본 바이트를 확인한다.
- 기존 검증 필터 `footnote_view::tests`와 `window_footnote_test::endnote_view_win32_preserves_and_isolates_note_selection_after_restart`를 같은 후보로 실행한다.

`git diff --check`와 고정 패치 지문 대조를 통과했다. 신규 Rust 테스트 컴파일·실행과 실제 HWND는 후속 Windows 슬롯에 남겼다.
