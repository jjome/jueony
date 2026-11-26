# NR-14 / NR-18 G099 같은 지문의 다른 미주 소유자

기준 `ff812573d3b6a96bac2ac266e7f66f6feb5811e6`. 문서 지문·종류·구역·본문 문단·컨트롤이 저장 기록과 다르면 복원 함수가 엔진에 후보 미주를 조회하기 전에 거절한다. 맞는 주소에는 기존 본문 복귀 바이트와 UTF-8 선택 경계의 재검증이 계속 적용된다. 기존 코드의 최종 동등성도 다른 주소를 거절했다. 이번 변경은 조회 전 소유자 확인이며, 이전 버전의 오복원을 재현한 결과는 없다.

새 회귀는 같은 텍스트의 별도 단순 본문 두 문단에 동일 값의 미주를 같은 바이트 위치로 만든다. 합성 HWP·HWPX를 각각 저장·재열기하고, 같은 지문에서 유효한 두 주소를 확인한 뒤 저장된 역선택을 원래 주소에서만 복원하도록 단언한다. 앞뒤 본문, Undo 비생성, 원본 바이트 보존도 포함한다.

Windows GNU Rust 1.93.1 `rustc --edition=2024 --test -Zparse-crate-root-only=yes apps/editor-native/src/footnote_view.rs` 종료 0, `git diff --check` 종료 0. 원시 로그 `build/g099-note-owner/parse.log`. 16번 패키지 영수증이 확인되지 않아 Cargo와 링크는 시작하지 않았다. 타입 및 HWP·HWPX 런타임 결과는 미확인이다.

다음 통합의 정확 필터는 `view_preferences::footnote_view::tests::endnote_view_rejects_another_supported_owner_with_the_same_fingerprint`이며 라이브러리 테스트다.
