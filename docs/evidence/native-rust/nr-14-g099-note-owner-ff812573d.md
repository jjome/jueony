# NR-14 / NR-18 G099 같은 지문의 다른 미주 소유자

기준 `ff812573d3b6a96bac2ac266e7f66f6feb5811e6`. 문서 지문·종류·구역·본문 문단·컨트롤이 저장 기록과 다르면 복원 함수가 엔진에 후보 미주를 조회하기 전에 거절한다. 맞는 주소에는 기존 본문 복귀 바이트와 UTF-8 선택 경계의 재검증이 계속 적용된다. 기존 코드의 최종 동등성도 다른 주소를 거절했다. 이번 변경은 조회 전 소유자 확인이며, 이전 버전의 오복원을 재현한 결과는 없다.

새 회귀는 같은 텍스트의 별도 단순 본문 두 문단에 동일 값의 미주를 같은 바이트 위치로 만든다. 합성 HWP·HWPX를 각각 저장·재열기하고, 같은 지문에서 유효한 두 주소를 확인한 뒤 저장된 역선택을 원래 주소에서만 복원하도록 단언한다. 앞뒤 본문, Undo 비생성, 원본 바이트 보존도 포함한다.

Windows GNU Rust 1.93.1 `rustc --edition=2024 --test -Zparse-crate-root-only=yes apps/editor-native/src/footnote_view.rs` 종료 0, `git diff --check` 종료 0. 원시 로그 `build/g099-note-owner/parse.log`. 16번 패키지 영수증이 확인되지 않아 Cargo와 링크는 시작하지 않았다. 타입 및 HWP·HWPX 런타임 결과는 미확인이다.

다음 통합의 정확 필터는 `view_preferences::footnote_view::tests::endnote_view_rejects_another_supported_owner_with_the_same_fingerprint`이며 라이브러리 테스트다.

## 오프라인 소형 실행

기존 release RLIB와 고정 Windows GNU 캐시를 읽기 전용으로 사용했다. 전용 uild/g099-note-owner/run.ps1은 후보의 시험 본문과 조회 전 소유자 비교를 추출하고, 기존 RLIB의 공개 보기·복원·저장소 포트에 연결한다. 내부 표지 바이트 단언은 공개 본문 복귀 위치 조회로 등가 확인했다. 후보 전체 라이브러리나 GUI는 링크하지 않았다.

첫 실행은 고정 바이트 위치가 실제 미주 문자열의 문자 경계에 해당하지 않아 종료 101이었다. 시료가 재열린 문자열에서 이모지의 끝을 계산하도록 변경했으며 제품 비교 로직에는 변경이 없다. 다시 실행한 --exact endnote_view_rejects_another_supported_owner_with_the_same_fingerprint --nocapture --test-threads=1은 종료 0, 1개 통과, 0.11초였다. HWP와 HWPX 모두 원래 주소의 역선택 복원, 같은 값·표지 위치의 다른 유효 소유자 거절, 두 본문 문단 및 원본 바이트 보존, Undo 비생성을 확인했다. 로그 untime.log SHA256 915167E175228AEBB1BD4CB1B3F10FA915B5393500EBDA1E0CD57EC83883FC29, 하니스 바이너리 SHA256 ADD3133B4641CEA976EE86E2A6AEEE1D4943AB0865BFF927FA89F3EE503E842E. 최초 실패는 untime-first.log에 남겼다.
