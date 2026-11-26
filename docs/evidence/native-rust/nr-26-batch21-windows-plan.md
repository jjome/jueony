# NR-26 21차 Windows 통합 검수 준비

로컬 main 4c5ec0513eff6cafa0fc636d9ff4c3a33cd25b3d에서 5fad0384d, 3fdc5c0f2, b55f25d03, 6edd13e69, 80814568a 순으로 적용했다. 충돌은 없었다. 고정 후보 f2524e789b806ccec1dc5967b055d4c4f452911a, 트리 e229e6e94153bddc22b5b9f55b2c22efbaa991d5. git diff --check 통과. N021 20차 SW_SHOW 시험 두 커밋과 아직 준비 중인 머리말·인수인계 후보는 포함하지 않았다.

별도 전개 소스의 절대 경로는 C:/Users/jjome/.codex/worktrees/jueony-nr26-g019-n022/jueony/build/nr26/batch21/product다. 같은 공식 257패치 ccf528d99a449241, upstream 1a76570e833917d15817415a53c09ad61ab3203f를 사용한다. 20차와 엔진 패치·준비 스크립트·앱 Cargo.lock을 대조했다. MenuCommand ID 294개 중복 0. 1852는 ParagraphStyleAlignment다.

20차 완료 영수증의 기존 56개 SHA-256 전부를 대조했다. 20차 보완본 아카이브·EXE·원시 로그와 각 표적의 명령·stdout·stderr·종료 코드 등까지 보존 목록 123개에 포함했다. 19차 N021 별도 재시도 로그도 기존 영수증으로 확인했다.

| 파일 | SHA-256 |
| --- | --- |
| product.tar | e4b4ef396c0f8645c7bea6efdedcea058849cacfbfb5b8d5a7173ec8cde1734e |
| preserved-before.json | 21a1a04dd07d4f436bb89bcbb5c2b9242f5838877174ed966cfc658821b7b280 |
| menu-check.log | f3dc745a18cc7c733934e60d1abdc1467898c57061f94882e8e03b665271340b |
| filter-source.log | 0911dc02d1c22cba0e625eae5ba5e47e61b07e34071f9b36a6a98f7775801775 |
| run-core.ps1 | 95cdcdda960d0a5c6e742d58652666b24842e8ede77b1c4c9cd7782c13b134dc |
| run-hwnd.ps1 | 972c9ae2db2d15cc9f1020dfcf3f43a2be23c39241ba9b03f28917e99b479471 |
| run-n016-lib.ps1 | 4cec37b0918f79eeaee9f5aafc054fd30bc7aa24bbe61ed6fe06e10d3d43338e |

준비된 타입 명령 Windows GNU cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native. 격리 구성에 --tests --features native-isolated-desktop-tests,model-loopback-tests를 추가한다. 링크는 기존 일관 257 Cargo 그래프·저메모리 옵션·단일 잡을 재사용하도록 준비했다. 세 실행기의 구문을 대조했다.

| 범위 | 예상 표적 |
| --- | --- |
| N032 활성 합성 채팅과 업무 왕복 | n032_regular_menu_reads_and_replans_without_document_edits |
| N021 기존 직접 셀 드라이버 | n021_ctrl_shift_edges_stay_in_direct_cell_in_both_formats |
| N016 미주 재시작 HWND | endnote_view_win32_preserves_and_isolates_note_selection_after_restart |
| 늦은 보호 후 사본 반입 | nr24_import_copy_uses_native_picker_and_selects_copy |
| 보호 대조 | history_picker_restores_both_formats_and_rechecks_late_protection, native_protected_tabs_follow_path_owner_after_workspace_switch |
| N016 소형 라이브러리 | view_preferences::footnote_view::tests::same_paragraph_endnotes_restore_only_the_saved_marker_and_page |

#16 성능 관측과 다음 큐 결정이 끝날 때까지 타입·컴파일·링크·실제 HWND 및 라이브러리 실행은 대기한다. 예상 표적의 모듈 경로는 새 EXE의 --list로 확인한다.

## 실행 결과

고정 f2524e789b806ccec1dc5967b055d4c4f452911a에서 공식 257패치 ccf528d99a449241, 잠긴 오프라인 Windows GNU 일반·격리 타입 검사 및 단일 저메모리 격리 앱 빌드가 모두 종료 0이었다. 링크 시작 시 물리 4,539,797,504바이트, 커밋 32,686,784,512바이트, 경합 컴파일러 0개. --list 등록 842개 중 각 별도 폐기 프로세스의 정확 표적 6/6 통과, 실패·미등록·시간 초과 0. 나머지 836개 미실행.

| 표적 | 결과 |
| --- | --- |
| n032_regular_menu_reads_and_replans_without_document_edits | 통과, HWP·HWPX 각 8개 완료 |
| n021_ctrl_shift_edges_stay_in_direct_cell_in_both_formats | 통과, 기존 직접 셀 드라이버 |
| endnote_view_win32_preserves_and_isolates_note_selection_after_restart | 통과 |
| nr24_import_copy_uses_native_picker_and_selects_copy | 통과, 늦은 잠금 거절 뒤 잠금 해제와 사본 반입 |
| history_picker_restores_both_formats_and_rechecks_late_protection | 통과 |
| native_protected_tabs_follow_path_owner_after_workspace_switch | 통과 |

N032 로그에서 두 형식 각각 success는 업무 없음, workspace-success는 활성 업무 안의 정상 승인·재계획, stale-workspace는 업무 왕복 후 응답 거절이다. 세 경우와 나머지 서버 오류·사용자 거절·정책·취소·선택 변경 사례 전부 verified였으므로 첫 실패가 없었다. N016 별도 라이브러리 same_paragraph_endnotes_restore_only_the_saved_marker_and_page는 1/1 통과했다.

| build/nr26/batch21 산출물 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | b9fa8f235a8624bab863710209aabb5c5caeb54977d1f8c56b27f0f6ca0f442c |
| type-regular.log | 0b2b0aeee92062f87ecb3a85920549e1f0dfcbeb4f3e75c67e613860160b4ad7 |
| type-isolated.log | 7e7a54dc7d173d9eacdcb24d45bab4d9fb1ad9f5ceacb715c5ee400c3bb2019a |
| cargo-test.jsonl | dc7319ee3df99d0e029c4b4ba16b895efb921cb32c145bcffad11180424caa3c |
| hwnd-driver.log | 4293649b4cb0b678bdedcfb6979cb3ff89c6e10fa2bcebfe48f4644e9cf15abd |
| N032 개별 stdout | cb1f2ce5abe74a82b809814ebcb9281e80971c34916939db65c9e66fd2c7f9df |
| optional-lib.exe | 85477ec8749521b5b508ebd54783934aa8fa6fdfdedf6803935a83099fd19b79 |
| N016 개별 라이브러리 로그 | 3cf6c0256c10a20f978fe31d7c40903bb33d43f26eef5bdbdc80f0ae38952d49 |
| preserved-before / after / after-optional.json | 21a1a04dd07d4f436bb89bcbb5c2b9242f5838877174ed966cfc658821b7b280 |

보존 항목 123개의 SHA-256은 주 실행 및 라이브러리 실행 뒤 모두 일치했다. 머리말·인수인계 후보, 정규 설치, 한글 2024, 물리 입출력 및 운영 계정·외부 모델은 이 기준에서 미실행이다.

## 기존 EXE의 비GUI 모듈 확대 회귀

제품 소스 f2524e789b806ccec1dc5967b055d4c4f452911a의 기존 build/nr26/batch21/optional-lib.exe SHA-256 85477ec8749521b5b508ebd54783934aa8fa6fdfdedf6803935a83099fd19b79를 기존 영수증과 대조했다. --list에서 정확한 모듈 접두사 등록을 확인했다. 각 모듈은 새 폐기 디렉터리를 TEMP, TMP, APPDATA, LOCALAPPDATA로 지정한 별도 프로세스에서 모듈 접두사 --test-threads=1 --nocapture로 실행했다. 기존 ignored 설정을 유지했다. 업무 ACL 사례는 tempfile 하위의 denied 폴더에만 정책을 적용하고 정리한다. 별도 빌드, 외부 모델, 운영 프로필 접근이 없었다.

| 모듈 | 등록 | 통과 | 실패 | ignored | 종료 |
| --- | ---: | ---: | ---: | ---: | ---: |
| view_preferences:: | 25 | 24 | 0 | 1 | 0 |
| document_history:: | 2 | 1 | 1 | 0 | 101 |
| workspaces:: | 39 | 39 | 0 | 0 | 0 |
| 합계 | 66 | 64 | 1 | 1 | |

view_preferences의 ignored는 fixture 자식 시험이다. 소유 시험에서 실행되는 자식의 별도 1건 출력은 상위 집계에 더하지 않았다. document_history의 첫 실패는 version_compare::tests::compares_two_git_versions_in_both_formats_without_editing_live_documents_or_history의 history_version_compare_tests.rs:31:91에서 발생했다. 합성 DocumentHistory 트리의 파일 바이트를 수집하는 fs::read가 Windows OS 33 파일 영역 잠금 오류를 반환했다. 비교 로직의 단언 전까지의 실패이며 해당 파일 경로나 잠금 소유자는 로그에 없다. 새 폐기 프로필에서 동일 EXE의 정확 표적만 한 번 재실행해 같은 줄과 OS 33을 재현했다. 최초 모듈 결과를 유지했다.

| build/nr26/batch21/module-regression 로그 | SHA-256 |
| --- | --- |
| test-list.log | 74bb5676071fff11009b2ba68c5b2ca6958ebc8e42601d5f320f3338b072f446 |
| view_preferences.stdout.log | d4577c42275533c31cddf0e37da55fcab8571501edcd2970e89ce13c9585cc67 |
| view_preferences.stderr.log | 642ffc1d32e5afa08ebee2bdce1370f1512afc5eae9bf5edca790ec16832d19a |
| document_history.stdout.log | c9af36095b8c80e3ab357c5a2dfb3f960390a6bb5d1423c4a9d6d72b11d69a00 |
| document_history.stderr.log | 197ca7ca123b7b519ebd89ed01c7d77b4b5dcffa785d9bdd48f379c7348188b4 |
| workspaces.stdout.log | 3e9f62e3fe2ee7e26adb19f9042c8de83be93d23b8d49a23b3155604df8663bb |
| workspaces.stderr.log | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| history-exact-retry.stdout.log | 2a7370b2d541173aa2567bd6a7108c43da078a8e81bbc65b3389d3577686b5e9 |
| history-exact-retry.stderr.log | 4537403e970c5a4ff79170a7f9f70e0dc3e20592ed2b9446e6dd5611f76787c7 |
| preserved-after.json | 21a1a04dd07d4f436bb89bcbb5c2b9242f5838877174ed966cfc658821b7b280 |

기존 보존 대상 123개와 라이브러리 EXE 지문은 모듈 실행 전후에 모두 일치했다.
