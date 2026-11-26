# NR-14 / B077 본문 누름틀 보기의 UTF-16 스트림 검증

기준 `d436c6ad571d77c339f51ce514f4b943c115e34b`. 일반 본문의 단일 ClickHere 누름틀은 주소·필드 ID·범위를 확인하더라도, 선택 복원에 쓰는 읽기 포트가 원래 UTF-16 오프셋과 문자 수를 대조하지 않았다. 쓰기에서 사용하던 동일 검사를 공유 소유자 검사로 옮겼다. 정상 값과 복합 필드 지원 범위, 저장 포맷 및 고정 엔진은 그대로다.

기존 래퍼의 합성 양형식 시험에 읽기 단언을 추가했다. 수정 전 HWP 재열기 및 체크포인트 복원 뒤 인메모리 문자 오프셋 하나를 손상시키자 읽기는 `Ok("기존")`을 반환했다. 수정 후 HWP와 HWPX 모두 `UnsupportedContent`를 반환하며 손상된 상태를 다시 쓰거나 정규화하지 않았다. 정상 Unicode 변경 사본을 동형식으로 저장·재열기한 뒤 읽은 값, 주소·ID·이름, 앞뒤 본문, 빈 값과 겹친 범위 거절 및 체크포인트 복원을 대조했다.

Windows GNU Rust 1.93.1 직접 `--test`로 현재 래퍼만 링크했다. 오프라인 엔진은 256패치 `2d33cc40da36477e`, 준비 매니페스트 SHA256 `F7B313C66EC97EF58B208DBF281AF11678A204301C2455F8D123234D16AE3539`. 재현 명령은 전용 `build/b077-field-view/verify.ps1 green`. 실제 필터는 `rhwp::fields::tests::body_input_field_value_preserves_identity_and_surrounding_text`에 `--exact --nocapture --test-threads=1`이다.

- 수정 전 표적 종료 101, HWP에서 기대했던 거절 대신 읽기 성공. `test-red.log` SHA256 `857C017D2054AB413991D92A89C230206A132B5A48DEF80740CCE90A49556EF4`.
- 수정 후 표적 종료 0, 1개 통과. `test-green.log` SHA256 `4C9FDB99EF02140F232C2370FDC410FB28C5B0BF5F8E09974D7045282ECF8767`.
- 같은 바이너리 `rhwp::fields::tests --nocapture --test-threads=1` 종료 0, 4개 통과. `test-fields.log` SHA256 `211A3C119B2D5F35A7C0E717AFCA9B9672841F301F1965EA32D3EAEFCAD30733`.

손상 입력은 재열기 이후 주입한 것이며, 손상 파일 자체의 파싱과 실제 Win32 선택 복원, 앱 Undo는 이번 실행 범위 밖이다.
