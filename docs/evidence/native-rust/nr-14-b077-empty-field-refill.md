# NR-14 B077 빈 본문 누름틀 재입력

후보 기준은 `88df8a80c66171c1f2a82a1e3fb2d011c8bbd2b7`이다. 합성 HWP·HWPX의 단일 본문 ClickHere 누름틀을 비워 동형식 원본으로 만든 후, 앱 공개 서비스로 다시 열어 보충 평면 문자를 포함한 값을 입력한다. 정확한 문단·컨트롤·필드 ID, 이름과 UTF-8 범위, 앞뒤 본문을 재열기한 별도 동형식 사본에서 확인한다. 잘못된 컨트롤과 오래된 버전을 거절하고, 한 번의 Undo로 빈 범위와 기준 인코딩을 복원하며 원본 바이트를 대조한다. 제품 변경을 요구하는 실패는 재현되지 않았다.

Windows GNU Rust 1.93.1 `rustc --edition=2024 --test --target x86_64-pc-windows-gnu`로 새 통합 시험 파일만 직접 링크했다. 읽기 전용 `package-27e4b1bc/target` 캐시에서 `libjueony_editor_native-6ea1aa7c3f703981.rlib`, `libtempfile-38a12221bd70d108.rlib`과 호스트/타깃 의존성 및 blake3 네이티브 검색 경로를 사용했다. 최신 기준의 본문 값 변경 경로와 비교했을 때 래퍼의 동일 값 검증 순서 변경이 있으며, 이 시험은 값이 바뀌는 분기만 호출한다. 정확한 88df8a80 Rust 라이브러리 재링크는 미실행이다.

`refill.exe empty_body_input_field_refill_preserves_owner_and_has_one_undo --exact --nocapture` 종료 0, 1 passed, 0 failed, 0.11초. 로그 `build/rhwp-wrap/b077-refill/test.log` SHA-256 `339a0f87e6e5c27fbf89ea1642f6787549f07d53b120a7266efba06f7d40a336`. 임시 입력·출력 및 환경 변수 디렉터리는 작업트리 아래로 격리했다. Win32·자동 갱신·읽기 전용·복합 필드는 이번 검수 범위 밖이다.
