# NR-26 여덟 번째 Windows 통합 검수

기준 4466436afee065c054f519f188af4026f2dc6a14. 3a00fd257, b0b48f9e6, 120198b6c, af7cf26d7, fe09c81ed, 810506b22, a9e333fdc, 77c5d81ca, 61f39c399를 지정 순서로 충돌 없이 적용했다. 후보 c2a0c0860d61f5e6ec4bbd24fb06046e978924c0, 트리 7ea1097e0f69bdd06cb57878016ddefb66478483, 전체 추적 소스 아카이브 SHA-256 42e0886c04465fff8b7882cd1db124a9376fe75897845c4c3f71d972c027a9c1.

Windows GNU Rust/Cargo 1.93.1. 준비 엔진 2d33cc40da36477e 256개 패치의 SHA를 후보에 대조했다. 준비 매니페스트 2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 첫 배치 7641811bb의 자체 오프라인 레지스트리와 타입 캐시를 재사용했다.

| 검사 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| 일반 앱 타입 검사 | 종료 0 | 4db0f72c202a15352941c2fbcba98e854c6ab37a7595a703c6f03ead151ad6e2 |
| 격리 Win32·루프백 타입 검사 | 종료 0 | 52db7e75f72631f290eb6d654757f65d47d3ab5beeafcd6adce59fd9bc3073aa |
| 정적 메뉴 ID | 293개 고유, 1031·1819·1849·1850·1851 등록과 디스패치 일치 | fad1c0377fdfee7486aaeeb55ceffa531e46e994f13f0a8ed230f502af3bde0a |

타입 검사는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native에 일반 또는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 적용했다. 격리 앱 단일 링크를 준비했다. 공통 소스 파일 목록 SHA-256 23f5aae0b53257e5fb835731125830dff9bba67acbc4d3ec5d9e2b3bbc7d66f1.

## 고정 후보 HWND

| 표적 | 결과 | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- | --- |
| native_protected_open_menu_hwp | FAIL (101) | 27301357e648b4bedb3a271a566c451910d925f74c349b523c9a5333c8396380 | 2f839112f18e0f89343dbfa6ceed4ca6a24d12e5d9f910fd663f763a1f347aa0 |
| native_protected_open_menu_hwpx | FAIL (101) | 17ed191f0f141784ab76495a254adcd258556ef7a3b1e1bcdf51ee715e264959 | 7902240988911f5241159d0972a950aea8169da95cdee41bc819a4318500f83a |
| native_password_copy_menu_hwp | PASS | f7e5d48e37a588a7a53e1b6d5f7cac1ffae581905b50aa4eac958c81f5ea6be3 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_password_copy_menu_hwpx | PASS | d90e2c0a82a80b753a9c3f945fb76b56e29168e1d1f16b77d068d4e72667cfd0 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_agent_candidate_menu_bounded_calls | PASS | 5d6aa0ae716047ccf1cb02c5a5b96c2c625b1dcef43c4b9059a6da39adc96503 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_agent_candidate_menu_delayed_document_identity | PASS | 35f9c09c804031a4ecbc8d359ebad34f8f5dbb1fa9b6e4d76fe2a33345ffe8bf | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_n005_hwp_3x1 | FAIL (101) | f8113929f9f6a038f0b58f4f9e45715af98e311011e7f1ce4425312c5325489f | 8f8359422cb224b35a85cad42157a83302433958bc0a599ecfc42a16399a34fc |
| native_document_tabs_isolate_document_state | PASS | 4f44d498f88de278a9294c53fe30b8a8fdeb1e9481e79ce3861b36912d28c974 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_local_open_reference_pair_keeps_selected_source_through_approval | PASS | 67988436335821c3eceb723ae6ae13bc46dcd664a678b4656c4d9cf1ada3fb7a | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |

합계 6 통과, 3 실패, 0 미실행. 시험 EXE SHA-256 21e7a3c08091836bffa5c47feb5e7d008fb609e23c1d4455a3a97f7c07bb44f1, 래퍼 rlib SHA-256 41096e7c6f9060b9327a3a02823c6f7d8ac809b76a1f127804d5d615d22c18fc. 메모리·경쟁 프로세스 게이트 로그 SHA-256 67e7e9d0c2a3eafc176da4bac7a6e8f965413e79575530d6d9e5d321a6799cac. 원시 소스·명령·로그는 전용 작업트리 build/nr26/c2a0c0860에 있다. 사용자 프로필, 실제 IME, 정규 설치, 외부 전송·실계정·물리 장치는 이 범위 밖이다.

가용 물리 4.50GiB, 커밋 여유 30.67GiB와 경쟁 프로세스 0개에서 한 번 링크했다. #01 R06 완료 근거 04845947a와 #04 작업트리의 기존 실행 기록을 확인했고, 실제 경쟁 컴파일러 부재는 링크 게이트로 별도 확인했다. 제외한 B120, R14, N024 및 #14 단독 파일 표적은 여기서 실행하지 않았다.

보호 Open 양형식은 하니스의 소유 모달 대기 20초에서 자식 종료 1, 최상위 종료 101이었다. 어느 모달 단계인지는 기존 로그에 없다. 초기 HWP 하니스의 내부 자식은 짧은 접두 필터로 2건을 선택했지만 실패 직후 종료했다. 기존 EXE의 전용 격리 자식 모드를 직접 --exact로 다시 실행해 한 건만 선택해도 같은 대기 실패였다. 재실행 stderr SHA-256 7e9858eef6b2a5de1cef7873e0cadede5e3ac64df00668b110fa652b0a76f328. HWPX 내부 자식은 처음부터 한 건을 선택했다. 실 제품 보호 Open 동작은 두 형식 모두 이 결과로 입증되지 않았다.

N005는 7차의 90초 타임아웃을 재현하지 않았다. 수동 3×1 승인에서 window_agent_subdivision_wire_test.rs:627의 개정 증가 기대값 1과 실제 0이 달라 종료 101이었다. window_table_cell_size.rs:163–166의 수동 HWP 입력 검증이 1×2, 1×3, 2×1만 허용하므로 3×1이 편집 포트 전에 거절된다. 이 표적에서 이후 Agent 승인 사례에는 도달하지 않았다. 제품과 하니스의 소스는 이 검수에서 수정하지 않았다.
