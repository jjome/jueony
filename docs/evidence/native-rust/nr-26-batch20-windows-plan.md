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
