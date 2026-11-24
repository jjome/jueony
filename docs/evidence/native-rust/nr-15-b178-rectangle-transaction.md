# NR-15 B178 · 한 축 크기 변경의 엔진 트랜잭션 경계

기준 `60d7b3b1501ed9813c17a8ad21fd960b8ef62575`. 공개 포트 연결은 엔진 경계 대기다. 고정 엔진 `14adbbf83c779371`에는 원래 꼭짓점을 보존하면서 대상 구역만 갱신하는 Rectangle setter가 없다.

## 변경 위치와 이유

고정 엔진의 `src/document_core/commands/object_ops/shape.rs`에서 별도 본문 Rectangle 명령을 추가하는 것이 최소 경계다. 기존 `set_shape_properties_native`는 호출 시 두 축 꼭짓점을 정규화한다. `set_document`는 한 축만 변경한 IR을 받아들일 수 있지만 문서 전체의 파생 상태를 다시 구축하고 canvas metrics를 지우며 내장 자원 epoch를 갱신한다. 공개 `document_mut`는 조판 캐시를 무효화하지 않으며 `recompose_section`과 `invalidate_page_tree_cache`는 엔진 내부 메서드다. 기존 raw 저널은 역연산 후 raw 복원 전용이다.

엔진 명령은 현재 구역·본문 문단·컨트롤 인덱스와 기대 치수를 확인한 다음 지정 축의 `common`과 `current` 치수만 갱신한다. 동일값이면 구역 raw와 리비전을 건드리기 전에 무변경으로 반환한다. 유효한 변경만 해당 구역 raw를 무효화하고 구역 재합성·페이지 재계산·렌더 캐시 무효화로 이어진다. 기존 범용 setter와 WASM 호출을 바꿀 필요는 없다.

변경 전에 양의 값과 엔진 좌표 표현 한계를 확인하고, 범위를 넘는 입력은 clamp 없이 거절한다. 상대 크기, zero sentinel, 변환·회전·대칭, 그룹, 중첩, 글상자·캡션은 이 첫 계약에서 거절한다. 주소는 명시적인 한 개의 직속 Rectangle이어야 한다. 앱의 승인 주소와 렌더 소유자가 일치하지 않거나 같은 화면 선택에 여러 후보가 잡히면 적용하지 않는다. 동일 문서 리비전과 선택 주소는 확인 직후 편집 진입점에서 다시 검증한다.

래퍼에는 `engine/rhwp-wrap/src/rhwp/objects.rs`의 주소 검증과 `atomic_edit`를 사용한다. `atomic_edit`의 스냅샷은 실패 복구용이며 사용자 Undo 이력은 `apps/editor-native/src/domain/services/editing.rs`의 버전 검사와 체크포인트를 통과한 실제 변경에 한 단계만 추가한다. 기존 `resize_inline_png`가 연결 선례다. Undo와 Redo는 setter 역호출이 아니라 스냅샷 경로를 사용해 구역 raw를 복원한다.

## 확인한 범위

`git diff --quiet 618855bc 60d7b3b1 -- engine/rhwp-wrap` 종료 코드 0. 기존 합성 Windows 바이너리를 재실행해 HWP·HWPX 너비·높이 각각의 도형 IR과 배치 및 동일 형식 재열기 네 경우가 다시 통과했다. 로그는 `build/b178-rectangle-transform/replay-60d7b3b1.log`다. [선행 표적과 빌드 명령](nr-15-b178-rectangle-transform.md)을 참고한다.

다른 작업의 릴리스 검증 중이어서 새 링크를 시작하지 않았다. 패치 번호는 배정하지 않았다. 실제 적용과 검증은 엔진 명령 및 정식 패치 준비 후 진행한다. 로컬 구역 무효화와 캐시 보존, 범위·회전·그룹·복수 소유·stale·동일값 거절, HWP/HWPX 인접 구역, 단일 Undo/Redo와 저장 재열기가 남았다.
