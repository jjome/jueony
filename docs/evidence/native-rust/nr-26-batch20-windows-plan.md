# NR-26 20차 Windows 통합 검수 준비

로컬 main d631c786465906b793b267473bc416180d9b746d에 40997cee9, 19fa805d0, fe1dcbb43, fbb73432e, 43b9f4494, b55f25d03, 052c83da4, 5fad0384d를 순서대로 충돌 없이 적용했다. 고정 후보 ca0ef6cfdcebcda6acc149c5fb9b9238ce12b4e5, 트리 2672dc60641c00c037c6ecd9c35a5f1a18075b18. git diff --check 통과. 별도 경로 build/nr26/batch20의 아카이브와 전개 소스를 고정했다.

19차의 원래 지문 26개를 다시 일치 확인한 뒤 19차 결과 EXE 3개와 아카이브·실행·재시도 기록 23개를 더해 49개 보존 항목을 기록했다. 기존 19차와 같은 공식 257패치 ccf528d99a449241, 고정 upstream 1a76570e833917d15817415a53c09ad61ab3203f 및 준비 매니페스트 SHA-256 51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390을 사용한다. 엔진 패치, Prepare 스크립트, 앱 Cargo.lock은 19차와 동일하다. 메뉴 ID 294개 중복 0. 1850은 ModelInsertLastRepeatedTitleRow다.

| 파일 | SHA-256 |
| --- | --- |
| product.tar | da9271b35f7a3cb3ca11705f0b1af8d23db51ac9bcce4e050aa5c1b2ed67ba04 |
| preserved-before.json | 270d9566fdd087b8034790600288c8a0594e217fa881514e8af8922522d6e4a1 |
| menu-check.log | 73edb475abc32b158e246dd6d700b6d22065a47dd3e32f220b1e669c5f5218a0 |
| filter-source.log | 1787ce06a9d96066f8e391a5809f8fd72dc549db9142d873f889dac16b5ebdc8 |
| run-core.ps1 | 647fca9526ff0fe52c8503ae252db86e71af746e7283219862502ae33ac18cd7 |
| run-hwnd.ps1 | 6ccd3e0aa379ee4410383f22ddb21c0495d5bb5311c4097ed83da08b1920da53 |
| run-n016-lib.ps1 | 0ac1d1c6a4d6be5f7261e3305942fbe43fd3669a3b1134406b279f0ee366a975 |

Windows GNU 릴리스 타입 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native다. 격리 구성에는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 추가한다. 앱 링크는 기존 일관 257 프로필에서 opt-level 0, debug 0, LTO 비활성, 링커 1스레드, 저우선순위로 준비했다. 세 실행기의 PowerShell 구문은 통과했다. #02 포커스 진단 적용 여부와 #05·#11 비경합 슬롯 확인 뒤 실행한다.

| 범위 | 소스에서 확인한 표적 |
| --- | --- |
| N007 양형식 | native_openai_n007_append_title_binary, native_openai_n007_append_title_xml |
| N021 중첩·직접 셀 | native_nested_cut_confirms_exact_leaf_and_preserves_sources_in_both_formats, n021_ctrl_shift_edges_stay_in_direct_cell_in_both_formats |
| N029 양형식 | n029_master_line_approval_structure_hwp, n029_master_line_approval_structure_hwpx |
| G111 | g111_tab_close_does_not_publish_zoom_after_a_workspace_switch |
| N032 | n032_regular_menu_reads_and_replans_without_document_edits |
| 별도 N016 라이브러리 | view_preferences::footnote_view::tests::same_paragraph_endnotes_restore_only_the_saved_marker_and_page |

실행 시 새 EXE의 --list에서 이름을 확정하고 합성 폐기 프로세스에 표적 하나씩 넣는다. 이 준비 기록의 타입·링크·실제 등록 및 표적 실행은 미실행이다.

## N021 포커스 보완 후보 결과

기존 준비 ref와 아카이브를 보존하고 별도 ref에서 72481773d, 43cd21bb47b2011ff51fd165805721339e140833을 순서대로 적용했다. 고정 후보 ef7693531731910d5d255ce138e050c45c54635e, 트리 1dbdff38692e05fdcdf37bc208b5992ae32bc8e7. 추가된 것은 N021 시험의 창 표시·활성화·첫 프레임 순서와 Windows import 및 근거 문서다. 잠금 파일, 엔진, 메뉴 선언은 기존 후보와 동일하다. 공식 257패치 ccf528d99a449241을 같은 준비 매니페스트와 Cargo 그래프로 사용했다.

일반·격리 Windows GNU release cargo check 종료 0. 같은 잠긴 오프라인 프로필의 opt-level 0, debug 0, LTO 비활성, 링커 1스레드, 저우선순위로 단일 앱 시험 바이너리 빌드 및 --list 종료 0. 링크 시작 물리 3,124,285,440바이트, 커밋 31,649,284,096바이트, 경합 0개. 등록 842개 중 아래 8건을 독립 폐기 프로세스에서 --exact --include-ignored --test-threads=1로 각각 실행했다. 6건 통과, 2건 실패, 미등록·시간 초과 0이다.

| 표적 | 결과 |
| --- | --- |
| native_openai_n007_append_title_binary | 통과 |
| native_openai_n007_append_title_xml | 통과 |
| native_nested_cut_confirms_exact_leaf_and_preserves_sources_in_both_formats | 통과 |
| n021_ctrl_shift_edges_stay_in_direct_cell_in_both_formats | 실패 101 |
| n029_master_line_approval_structure_hwp | 통과 |
| n029_master_line_approval_structure_hwpx | 통과 |
| g111_tab_close_does_not_publish_zoom_after_a_workspace_switch | 통과 |
| n032_regular_menu_reads_and_replans_without_document_edits | 실패 101 |

N007은 19차의 페이지 텍스트 표식 비교 실패 이후 두 형식 모두 통과했다. N021 직접 셀은 window_g019_test.rs:537:37의 첫 프레임에서 HRESULT 0x80004005, "Direct2D did not draw the initial page."를 반환했다. 이번 순서에서 포커스 확인과 키 입력보다 앞선 단계여서 직접 셀 계약은 미확인이다. N032는 chat_model_win32_test.rs:182:5에서 승인 하니스의 observed=None, expected=Some("gpt-4.1-mini")로 실패했다. 로그만으로 어느 합성 케이스의 제품 경로에서 요청 창이 보이지 않았는지 확정하지 않았다. 업무 왕복 거절까지 미입증이다.

같은 프로필의 독립 N016 라이브러리 view_preferences::footnote_view::tests::same_paragraph_endnotes_restore_only_the_saved_marker_and_page는 실제 1건 실행해 통과했다. 기존 49개와 원래 20차의 아카이브·영수증·실행기를 더한 56개 항목을 주 실행과 비GUI 실행 이후 모두 SHA-256으로 대조했다. 두 실행의 보존 기록이 기준과 일치했다.

| build/nr26/batch20-focus 산출물 | SHA-256 |
| --- | --- |
| product.tar | 7dcec83f813b99b0df9cfca0d0535b45d4c9e6001e31c5e883bccaa90ee8347b |
| isolated-app-tests.exe | 3266d3c9be604cf7abf94e7552d32705707ff1f82bd76d27dc696af8bf255d5e |
| type-regular.log | 067e6cfaad6f4f81ca5fc392b7b55235df87279319f088a9a391c510fffcf14a |
| type-isolated.log | 77f8266d3836c898dc78ef750333c08c1287364149f4be4988fcfdb5740d2bdb |
| cargo-test.jsonl | fcb542c40a72260532fcbc74d0d37a871d3509e8a99bd6b88aa3859f9c63b760 |
| hwnd-driver.log | 4a3d81ee0a56c7e2fa2cd1cb9a79c7bd14789be8485fa72f5af5a1bf9c2de1e4 |
| test-list.log | 0ec0dcec28c871e759260bb8a3d8b7dc2310d7917e277b36e8c7b34eae623ecc |
| N021 직접 셀 stderr | 04d1fb81f23da239fa8baca7ae7deff768a59b0e57547f2a77b0f018d0c4deb0 |
| N032 stderr | 19ffb5c83059a590a718dcb36b90b03a9dd413296d3f727ca9005e95d581c223 |
| optional-lib.exe | e44496b69f3b6e54f99d23e8fb16e4f7ec55a8b00152abf055f8e5082b0fe4d5 |
| N016 실행 로그 | 3cf6c0256c10a20f978fe31d7c40903bb33d43f26eef5bdbdc80f0ae38952d49 |
| preserved-before / after / after-optional.json | 56bfd97fad7535d7cfbf9725ba0613e3f58ba7b75e9168f57990a24f18e9f4ae |

G039 새 머리말 연결, 정규 설치, 한글 2024, 외부 모델·실계정 및 물리 장치는 미실행이다.

## 직접 셀의 별도 재실행과 반영 범위

같은 정확 필터를 18차와 19차 실행 파일로 새 폐기 프로필에서 순차 실행해 각 1건이 통과했다. 20차 실행 파일도 주 실행기 종료 뒤 새 폐기 프로필에서 정확 표적 1건을 통과했다. 최초의 포커스·첫 프레임 오류는 별도 재실행에서 나타나지 않아 원인을 확정하지 못했다.

로컬 main에는 N007 두 제목행 `b03d398c1`·`266088cf1`, N021 양형식 중첩 셀 `d7681cbe2`·`8818c3044`, N029 바탕쪽 비교 `105a81a1f`, G111 보기 소유 `17993a2cf`를 반영했다. 직접 셀 시험은 기존 표시 및 포커스 순서를 사용한다. 업무 왕복 뒤 AI 재계획은 승인 하니스의 실패 원인을 확인 중이다.
