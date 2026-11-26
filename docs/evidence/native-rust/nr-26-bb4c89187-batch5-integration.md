# NR-26 다섯 번째 Windows 통합 검수

기준 a239c796e. 9c849c7db, fbf737979, 0c10bb1ab, 69852124b, 61a68dc22를 지정 순서로 충돌 없이 적용했다. 후보 bb4c89187cc68b68b08487ce043a2d25028330f1, 트리 b9fc88a7a63d0e2a3d5f086c0f526cc317b5ba03, 전체 추적 소스 아카이브 SHA-256 084552de23d6283ab2feecd3c91ec502f4253ca1432def6e5ebfd6395a15bfe8.

Windows GNU Rust/Cargo 1.93.1. 준비 엔진 2d33cc40da36477e 256개 패치의 SHA를 후보에 대조했다. 준비 매니페스트 2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 첫 배치 7641811bb의 자체 오프라인 레지스트리와 타입 캐시를 재사용했다.

| 검사 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| 일반 앱 타입 검사 | 종료 0 | 2e4bd8a60aa98175824a5db688f9b5b59b697065653c84370bf67aaec6bd2946 |
| 격리 Win32·루프백 타입 검사 | 종료 0 | 4f1510bb98ade15d780ee7051ac110fd013103da462dd3f8721e4c8e46056934 |
| 정적 메뉴 ID | 293개 고유, 1849·1850·1851 등록과 디스패치 일치 | b5fcf03e05286df4d3b9e365839aa32b9dac166f193eb1faa0f1b2a7c413ffc4 |

타입 검사는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native에 일반 또는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 적용했다. 격리 앱 단일 링크를 준비했다. 공통 소스 파일 목록 SHA-256 82de232e23c94145be1dcc026982cfc385fb7419651521858f625a0a738cfc59.

## 고정 후보 HWND

| 표적 | 결과 | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- | --- |
| native_g110_cross_section_edges_are_read_only | FAIL (101) | ccd83e8492a75d3f8d4fc02d8105f74da942c370ff678e14666594256a6c698b | 5459fa92498338352b396ec8709a83f5fefe634bdefe3ea83db1d23033e36405 |
| native_openai_n007_append_title_binary | PASS | 05adf7df5689f0f002db3bf0750aaf2c38918ee4fcb19675123a8d6cade86d4f | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_n007_append_title_xml | PASS | b550f768f7dd8fb6ae4d8528ececde7f3ab47572aa0477f6017b5a5800e4b6b9 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_g110_delete_reverse_unicode_selection_preserves_source_and_one_undo | PASS | 63dade60676911341a7a520a0ebcabf38a6a44d9a479663039c1b7404c8130d8 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| g021_paragraph_measure_keys_roundtrip_and_preserve_input_target | PASS | 8a378cd399f4b2450f79d4f76e40fb0c45f1249b0042ee74d2e725836eda57ca | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |

합계 4 통과, 1 실패, 0 미실행. 시험 EXE SHA-256 7520e30b9b56df14973afcb2eac865056edd4e1452a6b0442c5e5c583ea0ab69, 래퍼 rlib SHA-256 4c8a78809722af28dbe73890b5a62e07c71b7b963b9c04b43440e5de7c3c6059. 메모리·경쟁 프로세스 게이트 로그 SHA-256 f7f79c2e9da712370f73ca513f1a1d666ca69376a051920ec48ca05dc4dd7a9b. 원시 소스·명령·로그는 전용 작업트리 build/nr26/bb4c89187에 있다. 사용자 프로필, 실제 IME, 정규 설치, 외부 전송·실계정·물리 장치는 이 범위 밖이다.

격리 HWND 앱은 경쟁 컴파일러가 없고 가용 물리 3.90GiB, Windows 커밋 여유 30.12GiB에서 opt-level=0, debuginfo=0, 링커 단일 스레드로 한 번 링크했다. 각 표적을 별도 프로세스·폐기 프로필로 실행했다. 1850은 HWP/HWPX 모두 확장 표의 요청·승인, 동일 형식 재열기와 Undo/Redo가 통과했다. 같은 구역의 G110 Unicode 역선택 삭제와 G021 여백 키도 통과했다.

구역 간 G110은 첫 HWP 반복에서 window_word_delete_test.rs:106의 has_read_only_body_span 단언으로 종료 101이었다. 그 앞의 구역 간 선택, 편집 및 붙여넣기 차단, 이전 쪽 명령에 따른 선택 해제, TSF 중 선택 해제 단언은 지나갔다. 소스에서 먼저 Ctrl+Shift+Home으로 문서 시작점에 활성 끝을 놓고, TSF 취소는 선택만 지운 채 캐럿을 유지한다. 새 Ctrl+Shift+Home은 선택 앵커가 없으므로 그 캐럿을 새 앵커로 쓰며 시작점과 같은 구역을 대상으로 한다. 이는 읽기 전용 다구역 선택을 다시 기대한 단언과 맞지 않는다. 다음 탭 전환 단계와 HWPX 반복은 해당 시험에서 도달하지 않았다. 새 후보나 추가 링크를 섞지 않았다. HWP 암호 사본 확장은 이 배치에 적용하지 않았다.
