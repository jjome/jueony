# 자동 복구 저장소 범위 고정

이 문서는 `apps/editor-native/src/adapters/recovery_scope.rs`와 대응한다. 평문 원본을 암호 원본으로 바꾸기 전에, 그 원본의 평문 초안이 놓일 수 있는 복구 저장소 하나와 초안을 쓸 수 있는 작성기 세대를 프로필의 복구 루트에 고정한다. [복구 게시 표식의 제품 적용 범위](../../../../docs/evidence/native-rust/nr-17-r05-recovery-fence-product-scope.md) · [자동 복구 스냅샷 저장소](recovery_store.md)

## 자기 계약과 사용 계약

- 원본 식별: `Jueony::recovery_scope_key`가 바인딩된 원본을 다시 확인한 뒤 볼륨 일련번호와 파일 ID의 다이제스트(`RecoveryScopeKey`)를 준다. 내용이 바뀌어도 같고, 같은 바이트의 다른 파일이면 다르다.
- 고정: `RecoveryScopePin::pin(root, store, key)`는 복구 루트 자체나 바로 아래 `workspace-{id}` 저장소만 받는다. 처음이면 세대 1로 기록하고, 같은 저장소면 기존 세대를 돌려주고, 다른 저장소면 `Moved`로 거절한다. 새 프로세스도 범위를 옮길 수 없다.
- 작성기: `publish_if_current`는 공유 잠금 아래 고정 기록이 같은 저장소와 세대를 가리킬 때만 게시 함수를 실행한다.
- 전환: 고정 기록은 단계(`Open`·`Converting`·`Protected`)와 전환 중 원본 경로를 함께 남긴다. `begin_conversion`은 배타 잠금 아래 세대를 올리고 `Converting`으로 바꿔 모든 작성기를 막는다. `conversion_survey`는 스키마 6 초안이 기록한 원본 식별로 고정 저장소의 이 원본 평문 초안을 고르고, 식별이 없거나 확인에 실패한 초안과 다른 저장소의 이 원본 초안이 있으면 `DraftsRemain`으로 막는다. 다른 원본의 초안은 그대로 둔다. `abort_conversion`은 `Open`으로 되돌리고, `finish_conversion`은 평문 초안을 지운 뒤 `Protected`로 바꾼다. `conversion_check`는 아무것도 바꾸지 않고 현재 단계와 같은 조사를 확인해, 화면이 암호를 묻기 전에 막는 이유나 지울 평문 초안 수를 알려 준다. 전환은 작성기를 멈춘 뒤 다시 조사한다.
- 재시작: `resume_protected_conversions`는 `Converting` 기록마다 디스크 원본을 다시 연다. 같은 식별의 암호 원본이면 고정 저장소의 평문 초안을 지우고 완료, 평문이면 되돌림, 원본을 찾거나 식별할 수 없으면 기록과 초안을 그대로 둔다.
- 실행 중 잠금: `begin_conversion`은 키별 `.scope-pins/<키>.live` 파일을 배타 잠그고 완료·되돌림·포기 또는 고정이 사라질 때까지 쥔다. 재시작 정리, 목록, 포기는 이 잠금을 잡지 못하면 그 기록을 건너뛰거나 `Converting`으로 거절하므로 실행 중인 전환을 건드리지 않는다. 비정상 종료하면 운영체제가 잠금을 푼다.
- 포기: `unresolved_conversions(root, store)`는 그 저장소의 진행 중 기록 가운데 지금 원본을 식별할 수 없는 것만 이유와 보관 초안 수와 함께 돌려준다. `discard_unresolved_conversion(root, store, key)`는 원본을 다시 식별할 수 있으면 재시작과 같이 정리하고, 아니면 기록을 `Abandoned`로 바꾼다. 원본 파일과 초안은 건드리지 않는다. `Abandoned`는 재시작 정리와 안내에서 빠지고, 작성기는 계속 `Abandoned`로 거절되며, 새 전환은 시작할 수 있다. 고정 기록의 단계 바이트 3이다(이전 바이너리는 `Corrupt`로 읽어 역시 거절한다).
- 고정 기록은 서명·스키마·키·세대·저장소 이름을 SHA-256으로 묶고, 임시 파일 작성·동기화·교체로 게시한다. 변조된 기록은 `Corrupt`다. 고정은 초안을 지우지 않고 원본 쓰기 권한도 주지 않는다.

## 로컬 IPR

1. 루트와 저장소를 정규 경로로 바꾸고 저장소 이름을 확인한다.
2. `.scope-pins/.lock`을 잠그고 키별 기록을 읽어 비교하거나 새로 쓴다.
3. 전환 확인은 배타 잠금 아래 현재 세대를 확인한 뒤 고정 저장소와 나머지 저장소의 초안 수를 센다.

자동 복구 작성기(`auto_recovery.rs`)는 원본 식별이 있는 초안을 고정 기록 안에서만 게시하고, 거절되면 창에 이유별 안내를 띄운다. 창 시작의 복구 선택 전에 중단된 전환을 정리한다. 전환 유스케이스는 [암호 원본 전환](../host_protected_conversion.md)에 있다.
