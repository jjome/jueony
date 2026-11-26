# NR-26 열 번째 Windows 통합 검수

기준 ee9205bf48a70c1b6a93aabaf9ec7884fb6732f7. 3a00fd257, b0b48f9e6, 120198b6c, af7cf26d7, 88e6104e4, 7eeaab15f, 3fe2c18cc, 9447c5846, bc0db62d9, acf95ca17, ecb7745ed, 2f1da8ea1을 지정 순서로 충돌 없이 적용했다. 후보 0d7b2e2693f724985dfdbe68f7bf53b218aba961, 트리 21527dd2621761ccbc94fed8c407af02e9bc75be, 전체 추적 소스 아카이브 SHA-256 966b9aa7d3a8dc8763f475d89df07940a92d3b5167d49ccb11cdf1fc813c49aa.

Windows GNU Rust/Cargo 1.93.1. 준비 엔진 2d33cc40da36477e 256개 패치의 SHA를 후보에 대조했다. 준비 매니페스트 2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 첫 배치 7641811bb의 자체 오프라인 레지스트리와 타입 캐시를 재사용했다.

| 검사 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| 일반 앱 타입 검사 | 종료 0 | 732ac98a6bb1c8f0fc540fd37f29ef778460a00b1d860fd922016f404e781542 |
| 격리 Win32·루프백 타입 검사 | 종료 101 | 6727291a1c8d4fd807e541291eaa27e22b2c1898c7db86118e7801606b1edd91 |
| 정적 메뉴 ID | 293개 고유, 1031·1819·1849·1850·1851 등록과 디스패치 일치 | fad1c0377fdfee7486aaeeb55ceffa531e46e994f13f0a8ed230f502af3bde0a |

타입 검사는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native에 일반 또는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 적용했다. 격리 앱 단일 링크를 준비했다. 공통 소스 파일 목록 SHA-256 eaea68ae37e2d60f726bb10f282e752dd213b8d50a8e338ea1b4d58768846c9c.

## 고정 후보 HWND

| 표적 | 결과 | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- | --- |
| native_protected_open_menu_hwp | NOT_RUN | — | — |
| native_protected_open_menu_hwpx | NOT_RUN | — | — |
| tab_close_confirmation_rejects_a_different_document_or_revision | NOT_RUN | — | — |
| rejected_tab_projection_leaves_the_session_and_documents_unchanged | NOT_RUN | — | — |
| native_document_tabs_isolate_document_state | NOT_RUN | — | — |
| g114_whole_table_clipboard_roundtrip_with_one_undo | NOT_RUN | — | — |
| endnote_view_rejects_another_supported_owner_with_the_same_fingerprint | NOT_RUN | — | — |
| native_openai_n009_stored_sum_refresh_uses_a_local_plan | NOT_RUN | — | — |
| native_local_reference_set_with_one_clean_parked_tab_uses_saved_source | NOT_RUN | — | — |
| native_local_open_reference_set_keeps_three_tied_sources_in_selection_order | NOT_RUN | — | — |
| native_openai_reference_uses_only_the_approved_open_tab_excerpt | NOT_RUN | — | — |

합계 0 통과, 0 실패, 11 미실행. 시험 EXE SHA-256 —, 래퍼 rlib SHA-256 —. 메모리·경쟁 프로세스 게이트 로그 SHA-256 —. 원시 소스·명령·로그는 전용 작업트리 build/nr26/0d7b2e269에 있다. 사용자 프로필, 실제 IME, 정규 설치, 외부 전송·실계정·물리 장치는 이 범위 밖이다.

ff812573d3b6a96bac2ac266e7f66f6feb5811e6 패키지 영수증 SHA-256 94a3518653501db7a78989f4e79a856af72f0c954acd76489b10520cb35d009f를 확인했다. 그 뒤 호스트의 Cargo·rustc·링커가 없는 시점에만 타입을 시작했다.

일반 앱은 통과했다. 격리 앱은 window_protected_open_test.rs:205의 E0502로 종료 101이다. steps.front()에서 빌린 값을 probe가 계속 보유하고, pop_front() 뒤에 probe.response_control을 다시 읽는다. response_control을 pop_front() 전에 복사하면 빌림 범위를 좁힐 수 있다. 이 원본 후보에서는 제품 및 하니스 소스를 변경하지 않았고 앱 링크는 시작하지 않았다. 보호 모달, 탭, 구조화 클립보드, 미주, SUM 및 연결 자료의 지정 런타임은 전부 미실행이다.
