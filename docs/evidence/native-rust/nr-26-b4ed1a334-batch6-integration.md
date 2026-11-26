# NR-26 여섯 번째 Windows 통합 검수

기준 d436c6ad571d77c339f51ce514f4b943c115e34b. ad7533028, de6ff8b77, 95a8a9da9, 9c849c7db, fbf737979, 88be6c8e7을 지정 순서로 충돌 없이 적용했다. 후보 b4ed1a334fbbfca422cf70ba3c9dab0105c08d07, 트리 6b0d5964919d9e8743520db17e4ca8c7d2c9a0f3, 전체 추적 소스 아카이브 SHA-256 f53334de4bba605b17019bb483641081b103f35df69bd404efce53909ad73825.

Windows GNU Rust/Cargo 1.93.1. 준비 엔진 2d33cc40da36477e 256개 패치의 SHA를 후보에 대조했다. 준비 매니페스트 2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 첫 배치 7641811bb의 자체 오프라인 레지스트리와 타입 캐시를 재사용했다.

| 검사 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| 일반 앱 타입 검사 | 종료 0 | 97502ebb17aa3a0f5b0649f780f8b20cfc6d86090694e65cdacb6c3176bb9c21 |
| 격리 Win32·루프백 타입 검사 | 종료 0 | 0625ee59b381ab5014ca9feb5eedfeb80f1393bc28af91f9ed970126c43e7404 |
| 정적 메뉴 ID | 293개 고유, 1031·1819·1849·1850·1851 등록과 디스패치 일치 | 2b9fc3c982b6fe8e290d174028db670946b9f05de9286a752ee103744fa985f3 |

타입 검사는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native에 일반 또는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 적용했다. 격리 앱 단일 링크를 준비했다. 공통 소스 파일 목록 SHA-256 245b5802a7070b9385674db4d8210267cdda5c73d323cdc57dec04c6f0d312c1.

## 고정 후보 HWND

| 표적 | 결과 | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- | --- |
| native_password_copy_menu_hwp | PASS | 6682d8e1d34830fafa4247a82861b1a18d493636d33df3b3a1808c4501680b3e | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_password_copy_menu_hwpx | PASS | fa34301026b191cd0b874a8ef798f1889357f0566c305e735437b4359b8e977c | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_reference_uses_only_the_approved_open_tab_excerpt | PASS | 01818f94f14da6a51621804dcc1b11196788e03288a5ae7c4d5e970b27e871d1 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_local_linked_open_reference_sends_only_the_approved_dirty_revision | PASS | 69a19bec436d42ad1caa67971cf6bf78940dfa3007cd29116f33f859bdf44982 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_g110_cross_section_edges_are_read_only_hwp | PASS | cfa879f77b0ad4d72c83296cff57b9f35436febe356921596cada70fcfbdf3de | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_g110_cross_section_edges_are_read_only_hwpx | PASS | 659122f78fe85edeee52259faf5c24c6157f84fd563954028b47a4c558fd89b9 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_g110_shift_line_edges_preserve_body_selection_and_sources | PASS | c301d29fcaf1b95d1774049f76a6dc217eb21b0cf25f848fd6c1bf9d4d1d5a6c | f307d8e95b13b8a6decd7fb6ae996275b09366006553771137553ca0141d14ee |

합계 7 통과, 0 실패, 0 미실행. 시험 EXE SHA-256 7b908fbceaa6e2445e70ebff717459bfa2dcafd801231cd40012c5921ddd6e37, 래퍼 rlib SHA-256 d1ef5cf1fd065ae5529e1d76730044aba95cf2c817143735221a8d70aaa221c1. 메모리·경쟁 프로세스 게이트 로그 SHA-256 3a4ffe976ff9ee1f6d7d1f72693d9829c1df4ba8543509b77388a355ba604c82. 원시 소스·명령·로그는 전용 작업트리 build/nr26/b4ed1a334에 있다. 사용자 프로필, 실제 IME, 정규 설치, 외부 전송·실계정·물리 장치는 이 범위 밖이다.

비경합 상태의 가용 물리 메모리 3.60GiB와 커밋 여유 30.20GiB에서 opt-level=0, debuginfo=0, 링커 단일 스레드로 후보 앱을 한 번만 링크했다. 래퍼·편집기 라이브러리·시험 앱이 모두 종료 0이었다. 실행 파일 --list에서 확인한 전체 이름을 each command JSON에 보존했다. 각 필터의 최상위 러스트 시험은 별도 프로세스와 고유 폐기 TEMP/TMP/APPDATA/LOCALAPPDATA에서 한 건씩 실행했다.

암호 사본은 HWP·HWPX 각각에서 승인 사본과 원본·dirty 개정 보존을 확인했다. 공식 OpenAI 참고 자료는 승인된 열린 탭의 발췌만 사용했고 로컬 메뉴의 양형식 활성 자료 시험도 통과했다. 이 두 시험의 provider는 합성 localhost/테스트 채널이다. G110 읽기 전용 다구역은 HWP·HWPX 각각에서 TSF 직후 캐럿과 반대쪽 경계로의 새 선택, 탭 전환을 확인했다. 같은 구역 Shift+Home/End 회귀도 통과했다. 앞선 bb4c89187의 TSF 직후 하니스 실패는 수정된 표적에서 재현되지 않았다.
