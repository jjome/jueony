# NR-26 열네 번째 Windows 통합 검수

기준 f514be8b99f6260a065b8e9a841612ccb47ae928에 05df0d9c9, 427614838, 703f4192f, d9684b44c를 순서대로 적용했다. 후보 4c9b407dd4a2faae39adef20d85c325d17b1922e, 트리 8824e29b107aff1058052208fd98b31927423a11, 전체 추적 소스 아카이브 SHA-256 436af36d2fac0f96f2d5cae3fbe0eb4660a5b5e8ff6d2c1fe9186d4e17bb13b4.

Windows GNU Rust/Cargo 1.93.1. 준비 엔진 2d33cc40da36477e 256개 패치의 SHA를 후보에 대조했다. 준비 매니페스트 2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 첫 배치 7641811bb의 자체 오프라인 레지스트리와 타입 캐시를 재사용했다.

| 검사 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| 일반 앱 타입 검사 | 종료 0 | c421d3a768768599a62f8d86c6699d40c9e862d9f807982376bebb9c3e77aa46 |
| 격리 Win32·루프백 타입 검사 | 종료 0 | 26a135d396c1dda856eab2a79a4435f87b8dc2705cfd8a6bc03ff47bcb3e6c2d |
| 정적 메뉴 ID | 293개 고유, 1031·1819·1849·1850·1851 등록과 디스패치 일치 | fad1c0377fdfee7486aaeeb55ceffa531e46e994f13f0a8ed230f502af3bde0a |

타입 검사는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native에 일반 또는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 적용했다. 격리 앱 단일 링크를 준비했다. 공통 소스 파일 목록 SHA-256 f285de3bed4a470d0d971ac6a2ec8b6286c7ae5f317a3beebf90e642a78b98e9.

## 고정 후보 HWND

| 표적 | 결과 | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- | --- |
| n015_rectangle_triple_ctrl_click_tracks_order_without_edit_focus | PASS | f8afd1ebe1153a4601a8466efdbeab5ee91561bb7d9b2e1f13e9e0553c45209f | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| n015_rectangle_triple_reopens_exact_order_in_both_formats | PASS | dc770146ad1528cf7310ed214284e07317aae090e827f2e488fe2e7748283fe8 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| n015_rectangle_pair_ctrl_click_order_reopens_without_single_edit_focus | PASS | 43d72e8e22912d950a6f186128439b086734b86cef731bc4736b83b7fd238702 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_document_view_restores_only_for_the_bound_file_and_workspace | PASS | cc79e9d9c2dc78dd08ee50c427d5a9f715978436d66383d4e1f2e5c20c53ec51 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_document_tabs_isolate_document_state | PASS | 027a75afcb01c4871fe16b106f97ecd16ac1e0e823c189919af92fbfab213bb2 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_basic_rectangle_paints_owner_bounds_in_both_formats | PASS | 6760ec7e2c44f536e31abb1072136a77fca5fb79c51e2fda45079a300895d640 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_g110_shift_line_edges_preserve_body_selection_and_sources | PASS | bd1ba5bedb54aba5378958ced3f6967b6074b7f8768b9a37c56db336c3d6235e | 2cc508b8cc8ee01e0a02ba779a3316fa51a62240c95d5f106b51ba16f54de0c3 |

합계 7 통과, 0 실패, 0 미실행. 시험 EXE SHA-256 0bb0872eda49b8e9cc314056fa4b24908aadff7be1dbea689aeefd054d39078c, 래퍼 rlib SHA-256 6de9ea97ff5e43a47df359e491e1bccd291df6e4a47ec8b175b6ca39e14b46d6. 메모리·경쟁 프로세스 게이트 로그 SHA-256 baf2275cb41a6dcfaeb951426d6f823c1fa82524756f50f3db8e7ff0fc231669. 원시 소스·명령·로그는 전용 작업트리 build/nr26/4c9b407dd에 있다. 사용자 프로필, 실제 IME, 정규 설치, 외부 전송·실계정·물리 장치는 이 범위 밖이다.

#05 근거 a8b5ac49f, #09 근거 50dc1e34e와 #16 f514be8b 패키지 완료를 확인했다. 패키지 영수증 SHA-256 b1b8b8c6a5f74b13019be216b8bd269e97a9b363ed4143ce2f96bbd438dbb5fe. 비경합을 확인한 뒤 타입을 시작했고, 가용 물리 3.83GiB 및 커밋 여유 30.23GiB에서 opt-level=0, debuginfo=0, 단일 링커 스레드로 시험 앱을 한 번 링크했다.

HWP/HWPX에서 삼중 Ctrl+클릭 순서·편집 포커스 차단·탭 전환, 같은 형식 재열기의 정확한 순서와 원본 바이트를 확인했다. 삼중 합성 시료 SHA-256 005573b4070f4b778d18a3b7672eca911a1b7a82d7a36044e433fb958add953a. 기존 쌍의 같은 형식 재열기, 단일 사각형 소유 경계 렌더, 문서·업무에 묶인 보기와 탭 격리, G110 줄 경계도 통과했다. 각각 별도 폐기 프로필의 정확 필터에서 최상위 한 건 통과를 검증했다.
