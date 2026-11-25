# NR-11 A030 백분율 줄 간격 래퍼

기준 `e309843083fd3f41041876da67f1a4e41c941429`. 공개 `body_percent_line_spacing`과 `set_body_percent_line_spacing`을 추가했다. 편집 대상은 백분율 줄 간격을 사용하는 한 구역·한 단·한 쪽의 일반 본문 한 문단이다. 입력 범위는 100–300%다. 다른 간격 방식, 불일치하는 기존 두 필드, 복합 문서와 변경 후 한 쪽을 넘는 경우는 거절한다. 현재 앱 메뉴 1686은 기존 승인 경로를 유지한다.

고정 엔진의 `apply_para_format_native`는 줄을 재계산하지만 `line_spacing_v2`를 갱신하지 않는다. 래퍼는 공개 `DocumentCore` 모델의 해당 모양을 복제하고 두 필드를 함께 설정한다. 완전히 일치하는 모양을 재사용하거나 새 자원으로 추가한 뒤 공개 모양 ID 설정 및 줄 재계산을 호출한다. 공유 자원의 내용은 수정하지 않는다. 기존 원자 편집은 예상 자원과 문단 모양 및 구역 모델을 확인한다. 같은 형식 저장은 엔진 직렬화를 사용한다.

keep 플래그가 켜진 합성 입력에서 `keepWithNext`와 `keepLines`의 기존 두 비트가 양형식 재열기 후 보존됐다. keep 편집 포트 및 keep이 페이지 경계에 미치는 효과는 이번 표적 범위 밖이다.

## 재현

- `pwsh -NoProfile -File build/a030-line-spacing-e3098430/wrapper.ps1`을 실행했다. 기존 오프라인 Rust 1.93.1 및 캐시의 `librhwp.rlib`와 현 `rhwp-wrap` 소스에서 `engine/rhwp-wrap/tests/paragraph_alignment.rs` 표적을 빌드했다. 종료 0. 빈 빌드 로그의 SHA-256은 `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`이다.
- `build/a030-line-spacing-e3098430/wrapper.exe --test-threads=1 --nocapture` 종료 0, 3개 통과. HWP·HWPX 모두 160%에서 250%로 바꾸자 마지막 줄의 캐럿 Y가 196.90에서 232.90 DIP로 이동했다. 같은 형식 재열기에서 두 줄 간격 필드가 각각 250이고 캐럿 위치, 본문, 직접 굵기·기울임 및 keep 두 비트가 유지됐다. 한 번의 체크포인트 복원으로 이전 Y와 인코딩 바이트가 복구됐다. 301%, 고정 방식 및 이웃 문단이 있는 입력은 거절됐다. `test.log` SHA-256 `f6861b0f17df8ec6cafd5a97a4f1c095b369dd0fc0c37f15e1e8a7dfa1cc3098`.

앱 통합 Undo, 실제 한글 앱, 설치판 및 전체 Cargo 검증은 미실행이다.
