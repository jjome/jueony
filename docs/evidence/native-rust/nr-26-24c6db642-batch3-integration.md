# NR-26 세 번째 Windows 통합 검수

기준 d7589ed1f. 8d30439ed, 608c54101, 6a64b5bbc, 1a9f313c8, cbc7d4df6, 18946c922, 90edd58a5, abb1e1962, 224737ff6, d591e256d, 35f236826, d546e61e8, 9489e8644를 지정 순서로 충돌 없이 적용했다. 후보 24c6db6423f629e1395b7d0fa7eb2819cc0dea65, 트리 f7b8f4013cd9d083c4846548f9300d8a8ea65744, 전체 추적 소스 아카이브 SHA-256 634616d3e2e28af6fb8ed9286571262a2d3d3663023d2c72cbc503c26ce0b03f.

Windows GNU Rust/Cargo 1.93.1. 준비 엔진 2d33cc40da36477e 256개 패치의 SHA를 후보에 대조했다. 준비 매니페스트 2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 첫 배치 7641811bb의 자체 오프라인 레지스트리와 타입 캐시를 재사용했다.

| 검사 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| 일반 앱 타입 검사 | 종료 0 | 35a9fe95e2838347b9ded3d0ef02760a7311d93507878d18630041c0640e2166 |
| 격리 Win32·루프백 타입 검사 | 종료 0 | 01b92f0314a4df2481b4b78e855c758f397edb384c08512ab98b4de4e2ee90be |
| 정적 메뉴 ID | 293개 고유, 1849·1850·1851 등록과 디스패치 일치 | b5fcf03e05286df4d3b9e365839aa32b9dac166f193eb1faa0f1b2a7c413ffc4 |

타입 검사는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native에 일반 또는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 적용했다. #08 소형 파일 흐름 완료 신호 이후 앱 링크를 준비했다. 그 시험은 후보의 HWND 건수에 포함하지 않았다. 공통 소스 파일 목록 SHA-256 a31c201232ac1d83d752834f03e888cd27543d1dfe5c1f08d26b917bf0fbaae1.

## 고정 후보 HWND

| 표적 | 결과 | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- | --- |
| native_openai_n007_last_title_binary | PASS | b51bd70c8ba27e175f2775b091fc4bf6aa3761c63063e0f48e9a08db84161acd | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_n007_last_title_xml | PASS | fce79b214c3ceb0c1c9aee7286270b473daa6d07cd5b62e800b41c2bda3126e7 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_n007_append_title_binary | PASS | 982532726a667f82bf20edc2f1e779cf92fa6581be97614485a3f3123ffb8b4d | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_n007_append_title_xml | PASS | a570a7d5b01370306c16a5176695040b7c2e890abd603d6e6956615c55afd455 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_g110_delete_reverse_unicode_selection_preserves_source_and_one_undo | PASS | 8e0f34ee5c9320bc63885c5a41f3029f872c267131832840cb53e54232a56d64 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_local_linked_open_reference_sends_only_the_approved_dirty_revision | FAIL (101) | e3c1d8ecee95f5297a1d2d7f0480d8c193397459bf62c9049d51ebe0b23d531b | 279cdc5ee7f3a9d61056c57b6748ca30237c8852e0866499b812a0823fb6d60f |
| native_password_copy_menu_preserves_source_and_dirty_revision | PASS | d0fe97c6c479a98150e147dff971ae570e315f60276327836f733a78d192c804 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| g021_paragraph_measure_keys_roundtrip_and_preserve_input_target | PASS | ca4de8f0cd80abfacebbbf10c82f78ba5a5c36af6acd6b5c33fccb1fc9c8f9d7 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |

합계 7 통과, 1 실패, 0 미실행. 시험 EXE SHA-256 bec29937bdeea0343072596409d2998dfb029dca50aa19a86e251c92f16ebad6, 래퍼 rlib SHA-256 a0dd590006e9216ec4d9c759ab9e299be1209fa6b0a9f0b4b0c3a4475063d582. 메모리·경쟁 프로세스 게이트 로그 SHA-256 28c5e5d08e8ab5a9c146cc688bee8a443f4d4a97c32ab6582a8192df9d06d0ab. 원시 소스·명령·로그는 전용 작업트리 build/nr26/24c6db642에 있다. 사용자 프로필, 실제 IME, 정규 설치, 외부 전송·실계정·물리 장치는 이 범위 밖이다.

1849·1850은 형식별 독립 테스트 프로세스 네 개에서 모두 통과했다. G110 역방향 Unicode 선택 삭제와 한 번 Undo, 1851 보호 HWPX 사본과 dirty 원본 보존, G021 문단 여백도 통과했다. 링크 시작은 가용 물리 4.57GiB, 커밋 여유 30.52GiB, 경쟁 프로세스 0개였고 opt-level=0, debuginfo=0, 단일 linker thread를 사용했다.

R07 열린 연결 자료 표적은 window_local_chat_test.rs:1065의 invoke_with_reference에서 모달 드라이버 관측 단계 0과 기대 4가 달라 종료 101이었다. 동일 EXE 및 새 폐기 프로필의 백트레이스 재실행도 종료 101이었다. 백트레이스 SHA-256 46f088f347525247ceb757235bcdc95314cb282631491aaaf7155c6d874a4386. 실패는 with_refreshed_selection / drive_reference의 메뉴 호출 중 확인됐으며, 해당 호출에서 승인된 dirty 인용의 전송까지 도달했는지는 입증하지 못했다. 어느 파일 형식 및 어느 호출 회차에서 처음 멈췄는지는 로그에서 특정되지 않았다. 원인 미확정 상태로 남기고 제품이나 하니스 소스를 수정하지 않았다.
