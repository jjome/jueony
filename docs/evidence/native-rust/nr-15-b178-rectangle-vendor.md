# NR-15 B178 · Rectangle 한 축 크기 변경 후보

기준 `4aa5ec852bf71b413365c82cd7752783603e024d`. vendor 패치는 `rect-size.patch` 접미사를 사용한다. 기존 마지막 shape.rs 패치 `footnote-number-size-api.patch`와 같은 정렬 접두사를 사용해 뒤에 놓았으며 기존 패치 255개의 이름·SHA-256·상대 순서는 동일하다. 고정 upstream `1a76570e833917d15817415a53c09ad61ab3203f`와 준비 스크립트를 유지했다.

- 후보 준비 ID `b6aa318a7e40efc6`, 패치 256개.
- 추가 패치 SHA-256 `18b03305f35e2b99a375c9863c1916f749ce267696f6234aca5d297e4f42bb29`.
- `scripts/Build-DocumentEngine.ps1 -PrepareOnly -Runtime Native` 통과. 작업트리의 upstream 경로는 고정 읽기 원본을 참조했다. 그 원본을 수정하지 않았다.
- 다른 위치의 공식 255패치 복사본에 추가 패치의 apply check, 적용, reverse check를 실행하고 `scripts/Test-NativePreparedEngine.ps1 -PreparedEngine build/rhwp-engine/source-b6aa318a7e40efc6 -ReferenceEngine build/b178-vendor/overlay`를 실행했다. 매니페스트의 순서·패치별 해시와 두 소스 트리의 파일 2,117개 SHA-256이 일치했다.

엔진 명령은 대상 문단에서 직속 Shape 제어가 하나인 경우만 허용하고 Rectangle의 공통·현재 크기를 요청 축에서만 바꾼다. 꼭짓점·원래 크기·앵커·채움·선은 그대로 둔다. 회전, 그룹, 좌표 변환, 잠금, 캡션, 글상자, 상대 크기, sentinel, 범위 오류와 기대 크기가 다른 요청은 거절한다. 동일값은 구역 raw 변경 전에 반환한다.

래퍼는 본문 면적과 왼쪽·위 정렬을 확인하고 기존 atomic snapshot으로 대상 외 구역·자원·기대 구역 모델이 보존되는지 확인한다. 테스트 `direct_rectangle_axis_preserves_owner_and_checkpoint_in_both_formats`는 HWP·HWPX 재열기와 기존 체크포인트 복원, 잘못된 치수·기대 크기·회전·그룹 수준·중복 Shape 거절을 대상으로 한다. 앱/Win32 연결과 Undo 이력 기록은 다음 단계다.

가용 메모리가 약 1.16GiB인 시점이 있었고, 타 작업의 일반 릴리스 검증이 계속 진행 중이었다. 새 엔진 Rust 컴파일·링크와 이번 회귀 테스트는 실행하지 않았다. 준비 및 매니페스트 검증 결과는 `build/b178-vendor/prepare.log`, `build/b178-vendor/manifest-check.log`에 있다.
