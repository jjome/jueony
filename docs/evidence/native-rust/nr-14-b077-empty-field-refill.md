# NR-14 B077 빈 본문 누름틀 재입력

후보 기준은 `88df8a80c66171c1f2a82a1e3fb2d011c8bbd2b7`이다. 합성 HWP·HWPX의 단일 본문 ClickHere 누름틀을 비워 동형식 원본으로 만든 후, 앱 공개 서비스로 다시 열어 보충 평면 문자를 포함한 값을 입력한다. 정확한 문단·컨트롤·필드 ID, 이름과 UTF-8 범위, 앞뒤 본문을 재열기한 별도 동형식 사본에서 확인한다. 잘못된 컨트롤과 오래된 버전을 거절하고, 한 번의 Undo로 빈 범위와 기준 인코딩을 복원하며 원본 바이트를 대조한다. 제품 변경을 요구하는 실패는 재현되지 않았다.

Windows GNU Rust 1.93.1 `rustc --edition=2024 --test --target x86_64-pc-windows-gnu`로 새 통합 시험 파일만 직접 링크했다. 읽기 전용 `package-27e4b1bc/target` 캐시에서 `libjueony_editor_native-6ea1aa7c3f703981.rlib`, `libtempfile-38a12221bd70d108.rlib`과 호스트/타깃 의존성 및 blake3 네이티브 검색 경로를 사용했다. 최신 기준의 본문 값 변경 경로와 비교했을 때 래퍼의 동일 값 검증 순서 변경이 있으며, 이 시험은 값이 바뀌는 분기만 호출한다. 정확한 88df8a80 Rust 라이브러리 재링크는 미실행이다.

`refill.exe empty_body_input_field_refill_preserves_owner_and_has_one_undo --exact --nocapture` 종료 0, 1 passed, 0 failed, 0.11초. 로그 `build/rhwp-wrap/b077-refill/test.log` SHA-256 `339a0f87e6e5c27fbf89ea1642f6787549f07d53b120a7266efba06f7d40a336`. 임시 입력·출력 및 환경 변수 디렉터리는 작업트리 아래로 격리했다. Win32·자동 갱신·읽기 전용·복합 필드는 이번 검수 범위 밖이다.

## 88df8a80 정확 기준 재검증

`d90f37f5c10ba508379cc97fa3b5d3af303fc02e`와 비교해 앱 Cargo.toml·Cargo.lock, 전체 엔진과 패치, 필드 타입·어댑터·편집 서비스가 일치했다. 두 커밋에서 `host.rs`와 `jueony.rs`의 차이는 자동 저장 이력 복구에 한정됐다. 이 시험은 일반 `save_new_file` 경로를 호출한다.

`88df8a80`에 시험만 추가한 후보에서 앱과 래퍼 RLIB를 다시 컴파일했다. 오프라인 엔진 캐시의 dep-info와 준비 매니페스트를 확인했고, 원래 준비 매니페스트와 upstream SHA `1a76570e833917d15817415a53c09ad61ab3203f`, source ID `2d33cc40da36477e`, 256개 패치 이름·해시가 일치했다. Windows GNU 1.93.1에 기존 의존성 캐시를 연결했다. 전용 작업트리 `build/rhwp-wrap/b077-exact/build.ps1`을 실행한 뒤 `refill.exe empty_body_input_field_refill_preserves_owner_and_has_one_undo --exact --nocapture --test-threads=1`을 격리 환경에서 실행했다.

- 라이브러리·시험 링크 종료 0. 앱 RLIB SHA-256 `ca48e5b170e68bb35aad9368363241e89d464cf7b9c63d3e55dd263d03a59eba`, 래퍼 RLIB `9337330d6e3129d7d772a61bd9f5e4538cbf2a2e977a2831ed563fd2f2910786`.
- 실행 종료 0, 1 통과, 0 실패, 0.55초. HWP·HWPX 모두 저장·재열기, 정확한 필드 소유·범위와 주변 본문, 잘못된 대상·오래된 버전 거절, Undo 한 번, 원본 보존을 다시 확인했다. 이전 캐시 실험과 타입 또는 결과 차이가 관측되지 않았다.
- `test.log` SHA-256 `a66e415f362738ffe747e3b630649b99e92a82f9f72617c54593bc6d5a8ffd01`. `build.log` SHA-256 `980cd31bb0ea027c731621c5ea2c45efac4e5dd50ebd5e0962e50a5f5ffab14a`. GUI 링크와 UI 실행은 생략했다.
