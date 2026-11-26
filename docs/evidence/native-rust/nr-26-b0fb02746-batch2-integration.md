# NR-26 두 번째 Windows 통합 검수

기준 e094c55d57ad6643d74cd9aef25e6e8ef1c220c4. e51980bc0, ef6937267, 6d8f9f4a4, 7d31e77a8, 8d30439ed, 4b17974e8, 21e7d2514, 77ca22d1c, 8b43d4159를 지정 순서로 충돌 없이 적용했다. N022와 기존 캡션 수정을 다시 적용하지 않았다. 후보 b0fb02746bfdc957bbd6a303df2fecd84428b1d3, 트리 d476aa42a67fdeca052efe4a8de95beb959d3f14, 전체 추적 소스 아카이브 SHA-256 26c8feae5a8eeecea1f4d0ba4db4699afe512f5e9f4adaa501468a54779dace8.

Windows GNU Rust/Cargo 1.93.1. 준비 엔진 2d33cc40da36477e 256개 패치의 SHA를 후보에 대조했다. 준비 매니페스트 2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 첫 배치 7641811bb의 자체 오프라인 레지스트리와 타입 캐시를 재사용했다.

| 검사 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| 일반 앱 타입 검사 | 종료 0 | 36f669d762ad04df3c0fba250e8a52062732ac83052ea4919d2f9b4e581b027a |
| 격리 Win32·루프백 타입 검사 | 종료 0 | 3fb8fea0cd2b1fa6f48b922e66be1034610487f9542cd0df5b70560a7184b974 |
| 정적 메뉴 ID | 291개 고유, 1849 등록과 디스패치 일치 | 5fb43d8568498da98f6075e6d36fbf6ea2837f2a3e6c5e4a30840daf45872c73 |
| N022 합성 키 상태 추출 | 2건 통과 | ff55cf346d1209f6d7c6c0851861b85ad59e79a96d6a1ca244086a37d3128507 |
| 한글 상단 캡션 기존 백엔드 | 1건 통과 | b18bb15a45ae83341804d3f832215328f7d7b8a4da95ad44c1fd963fd14e3fa3 |

타입 검사는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native에 일반 또는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 적용했다. N022는 동일 함수 파일의 Git blob을 대조한 첫 배치 추출 EXE로 Ctrl+F7/F8 방향과 반복 입력을 확인했다. 한글 캡션은 기존 NR-23 하니스 EXE SHA-256 4fc3560cd2eff68cca830a80c4af319d079b14dcda3a30d336a750813bbaf4c4를 복사해 폐기 경로에서 재실행한 호환 증거다. 이 두 결과는 후보의 HWND 실행 건수에 포함하지 않았다.

## 고정 후보 HWND

| 표적 | 결과 | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- | --- |
| g019_tab_switch_drains_source_commit_and_late_updates_cannot_cross_documents | PASS | e105134335a33bddece0972fabc59a2caa468cb55b66fc912fbfb829bedf99ff | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| g020_default_style_shortcut_roundtrips | PASS | 197a9a54a1373b8b80f3b1e74478d7034dcb1147fd9ef061f129340ee35b367a | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| g021_paragraph_measure_keys_roundtrip_and_preserve_input_target | PASS | 6df0d38746360a050277ff24704f836259c48814bc042d9200c0fc06fa59657b | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| n022_margin_chords_preserve_table_cell_and_body | PASS | d43d4372ecebf307c30b4946baa132fca98634b51712f82a20376c284997d101 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| n021_endnote_end_and_shift_home_edit_in_both_formats | PASS | c5413ce1fb2d4d201f36c23c69b1a76a92cfd2afcb2aaff2ff0fe99d2ef84f1f | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_n007_last_title_both_formats | FAIL (101) | 61837dfae83c5dcbdc5c59494d9d62648f31307f0652e1419b08d18524afd62a | fab604ae54bd0fc91401860b56c0cb27f4ef2eb87b4ce33dc3f535effa1a394b |
| native_n006_edits_positioned_caption_after_approval | PASS | 60db79ad7b8035e0e9769c029a43fad8ea648ce3ec0142993ac86a3a1aeeece2 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_n038_records_and_replays_split_top_caption | PASS | 96c55efef1219b1105aba7261df18c379d8b9c153a962560d2087244d1b5296a | c85faf41b8e4704fff86b8dfa4bc96e00418eaf281005851575cca8162dfe250 |
| same_workspace_dirty_tabs_restore_only_their_own_text_box_selection | PASS | b180531d91f7cecea75712d668ceb19fffd790f0eaa03ca5489ae667da4527a3 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| caps_approved_print_pages_before_pdf_generation | PASS | 062d24afaa4e82e6efc6f0eb09cf207db30435b235dde9e1a497e572663d094a | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| n020_style_modal_routes_keys_to_the_owned_dialog_and_rechecks_context | PASS | 9d469788b9fc5c0eb96a8b490a0a5918b71268367e5bfccd56887b7f74c59489 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| a001_openai_menu_sends_only_approved_prompt_and_opens_an_approved_new_tab | PASS | 52de3e7d97ee8bbe8d50dd6574414443d19f8bca612c013771977044878681b4 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |

합계 11 통과, 1 실패, 0 미실행. 시험 EXE SHA-256 6d28d61c7833fec1581b1bd613e54c6c5cbb479473249635a600eb1bb343a82f, 래퍼 rlib SHA-256 cd1b347066e0781a39395c307955f7675e783082b9b3869c741e5c719af892cf. 메모리·경쟁 프로세스 게이트 로그 SHA-256 811a26f6d95f4f450e33c4610292fa844532cd9703d7a69571383c6e231a34dd. 원시 소스·명령·로그는 전용 작업트리 build/nr26/b0fb02746에 있다. 사용자 프로필, 실제 IME, 정규 설치, 외부 전송·실계정·물리 장치는 이 범위 밖이다.

## 1849 실패 경계

가용 물리 메모리 3.97GiB, 커밋 여유 30.45GiB, 경쟁 컴파일러 0개에서 opt-level=0, debuginfo=0, 단일 linker thread로 앱 하나를 링크했다. 래퍼·앱 라이브러리·앱 링크 모두 종료 0이었다.

1849의 HWP 경로는 마지막 빈 제목행 삭제, 생존 셀 6개, Undo 1회, 보호·늦은 변경 및 TSF 보류 해제를 통과했다. 같은 worker 스레드에서 두 번째 형식 처리로 넘어간 뒤 chat_model_win32_test.rs:130에서 모델 관측값 None과 기대 Some("gpt-4.1-mini")가 달라 종료 101이었다. HWPX 편집 승인은 실행 로그로 입증되지 않았다. 테스트가 첫 Window를 drop한 뒤 같은 스레드에 두 번째 Window를 만드는 구조와 WM_DESTROY의 PostQuitMessage(0)를 확인했다. 남은 WM_QUIT가 다음 모달을 조기 종료했는지는 계측하지 않았다. 두 형식을 형식별 별도 테스트 프로세스로 실행하는 방안은 후속 하니스 후보로 남긴다. 제품 코드와 고정 후보를 수정하거나 다시 링크하지 않았다.
