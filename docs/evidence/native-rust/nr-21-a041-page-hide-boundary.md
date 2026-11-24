# A041 쪽 감추기 네이티브 Agent 의존성

기준은 `7f39da54cd6d837d7ea7c786a421ba7a8aa0bf0a`, 준비 엔진은 `51a97fdb577378f1`이다. 이전 앱의 `wire-schema.mjs`에는 `set_page_hide`와 머리말·꼬리말·바탕쪽·테두리·채우기·쪽 번호의 여섯 플래그가 선언되어 있다. 이 기준의 `engine/rhwp-wrap/src`와 `apps/editor-native/src`에는 대응하는 읽기·편집 포트가 없다.

준비 엔진의 `document_core/commands/formatting.rs`에 있는 `get_page_hide_native`와 `set_page_hide_native`는 구역·문단 인덱스를 받는다. 해당 문단의 첫 `PageHide`만 조회·변경하며, 모든 플래그가 거짓이면 첫 컨트롤을 제거한다. 이 API에는 표시 쪽에서 원래 본문 문단을 소유자로 결정하거나 중복 컨트롤을 거절하는 계약이 없다. 쪽 번호를 문단 인덱스로 넘기면 다른 쪽 또는 공유 문단을 편집할 수 있다.

재착수에는 먼저 래퍼에서 유일한 원래 본문 소유자를 증명할 수 있는 좁은 읽기·편집 포트가 필요하다. 이때 동일 문단이 여러 쪽에 걸치거나 쪽 안에 경쟁하는 컨트롤이 있는 경우를 거절하고, HWP/HWPX별 저장·재열기에서 여섯 플래그 및 비대상 쪽을 확인해야 한다. 그 포트 위에서 앱·현재 쪽·리비전 캡처와 기존 사본 검사 및 단일 Undo를 검증할 수 있다. 이번 변경은 의존성 근거만 추가한다.
## 상대 경로 통합 시험

`native_r10_context_boundary.rs`에서 상대 경로로 불러오는 `agent_review.rs`의 A043 하위 모듈을 기존 Windows GNU 오프라인 릴리스 캐시와 폐기 프로필에서 컴파일하고 실행했다.

```powershell
cargo test --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/native-six/cargo-target --test native_r10_context_boundary a043_synthetic_line_number_review_checks_context_and_reopens_copy -- --nocapture --test-threads=1
```

종료 코드 0, 1건 통과, 실패 0건, 필터 제외 31건이다. `build/rhwp-wrap/a041/relative-module.log` SHA-256은 `b96887be94df2fb664467856361fe8d842124aeaa91c1ab70cad622b8df58f51`이다.
