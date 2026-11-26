# NR-26 35차 Windows 통합 검수 준비

기준 `f26e8060c78dee5d23a33dca71ea8f04863e03a6`에 N005 HWP 4×2 `a8f124ec5a029a3843650bd1d201154d343be221`, G129 DOCX 번호 시작 값 `bae9bfff2653ea7e25c0a5be494aa070bfd15a91`을 순서대로 충돌 없이 적용했다. 준비 소스 `84815a21f242d59464776bdfbfbe9780c252cacd`, 트리 `6d26f1fb3ecbf9e12f7f94052b9b3b5bb372c853`, 아카이브 SHA-256 `6c1527f6832e76a4864d2808659f1281c6615189bb08fca1ac37854a6727523a`. 메뉴 295개 중복 0, 1831은 ModelSubdivideBoundedGrid다. 공식 ZIP과 34차 원문·실패 로그·EXE를 포함한 1521개 SHA-256을 대조해 `build/nr26/batch35-preparation/preserved-before.json`에 보존했다.

승인 신호 뒤 동일 공식 257 엔진과 잠긴 Windows GNU 캐시에서 `run-core.ps1 -IsolatedSlotConfirmed`로 일반·격리 타입, 앱 단일 링크, 합성 폐기 프로필을 실행한다. 세 HWND 후보명은 `native_openai_n005_hwp_4x2`, `native_openai_n005_hwp_3x3`, `native_openai_n005_hwp_2x3`이다. `run-file.ps1`은 기본 기능 `--test native_docx_table_copy`로 `explicit_decimal_labels_reopen_with_proven_start_override`, `simple_table_copy_reopens_with_cells_and_keeps_both_files_on_rejected_saves`, `body_paragraphs_stay_on_either_side_of_the_reopened_table`을 실행하도록 준비했다. 실행 시 각 EXE의 `--list`로 정규명을 확정한다. 스크립트 3개 PowerShell 구문 검사와 지정 범위의 `git diff --check`가 통과했다.

래퍼 원 작업의 새 2건 포함 11건은 [N005 근거](n005-hwp-4x2-9f69a507.md)에 있다. 이번 준비의 타입·링크·런타임은 모두 미실행이다. `ddb5a56d8` 공식 ZIP의 빌드·링크 종료 신호 뒤 시작한다. R12, G038, 결재 Excel 한 인스턴스 후보는 후속 신호를 기다린다.

## G129 연속 번호 최종 입력

확대 고정 `d872748cb9c6bff4a6a04b1ed0e6d564163de479`에서 별도 `codex/jueony-nr26-batch35-final`을 만들고 `76f11244d5c506b15d2d14ab6415f75932fd780c`만 적용했다. 최종 소스 `83396f2fd0e2befa9575ca57f0716c3f116af908`, 트리 `99c12414199db56eed7d22a3df827b1d8e72d1b5`, `build/nr26/batch35-final/product.tar` SHA-256 `caea1c09facb9a8b691c708752b21c6b7f2d43d5afdaf39966c7cbff65d4b0a5`. 앞선 두 고정 입력을 포함하여 1551개 파일 지문을 다시 확인했다.

파일 표적 `explicit_decimal_labels_reopen_with_proven_start_override`는 기존 한·두 항목과 시작값 및 세 항목의 정수 상한과 초과를 포함한다. HWND 8건, 파일 3건은 같은 이름으로 유지한다. `git diff --check`와 실행기 세 개 구문 검사 통과. 이번 후보의 새 타입·링크·런타임은 공식 ZIP 뒤의 실행 승인 신호를 기다린다.

## 최종 35차 실행 결과

공식 ZIP 완료 신호 뒤 고정 `83396f2fd0e2befa9575ca57f0716c3f116af908`에서 Windows GNU 257 `--release --locked --offline --jobs 1` 일반·격리 타입과 격리 앱 단일 링크 종료 0을 확인했다. Win32는 실제 등록명으로 각 폐기 프로세스에서 `--exact --include-ignored --test-threads=1 --nocapture` 한 건씩 실행했다. Win32 7/8건, 기본 feature `--test native_docx_table_copy` 3/3건 통과. 처음 두 파일 컴파일 게이트는 다른 Rust 프로세스로 닫혔고, `run-file-wait.ps1`은 비경합 상태에서 같은 소스를 빌드했다.

- N005 HWP 4×2·3×3·2×3 모두 통과.
- R12 종료 취소 통과. 잠긴 파일 저장 실패는 HWP 미저장 시료 및 delete 공유 거절 → 소유 확인창 → 동기 WM_COMMAND 6 → ask 반환 6 → 파일 접근 권한 오류를 여는 단계까지 갔다. 이후 WM_CLOSE가 15초 안에 반환되지 않아 격리 자식 124, 표적 101이었다. 오류창 닫기·포커스 복원과 HWPX는 확인되지 않았다.
- 1853 Excel C2 → 같은 업무에서 적용·저장 → 명명 제출본 비교와 예산 셀 이동 → Undo/Redo와 저장 이력 확인이 HWP·HWPX 모두 통과했다. 1811 수동 결재 비교 및 1853 직접 통제도 통과했다.
- DOCX 시작값·연속 세 항목·정수 상한/초과, 단순 표와 기존 대상 보호, 본문 순서 모두 통과했다.

34차·35차 준비본을 포함한 1551개 경로와 지문은 앱과 파일 시험 후 각각 차이 0, 합성 시료 8개도 차이 0이다. 한글 2024, 실계정, 물리 장치와 운영 환경은 미실행이다.

| build/nr26/batch35-final 산출물 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | e07b5a6c33280b18267e8670c211a9120e6be6d17c597a74b0b99aa6ba2e9cf0 |
| optional-docx-table-copy.exe | 5bdeb0593fda3ac9aa7626aac246aed331c765563e8816556126f5934192ee25 |
| approved-hwnd/r12_failed_save_on_window_close_restores_chat_focus_with_parked_dirty_tab.stderr.log | f9f6c9d9f744b13488d6a60d7119731ca4cad2f72a4805a546ea1db664b2e389 |
| approved-hwnd/excel_approved_budget_cell_reopens_named_history_and_jumps_in_both_formats.stderr.log | f950591a02be105eddad32327acd34059251ad29fcef29cf4a53a762602e0157 |
| approved-hwnd/native_openai_excel_c2_citation_replaces_selected_budget_cell.stdout.log | b97fcdc446883f4bfe2731152cdc9ee91b6daac51273667029ec4f4ff8268579 |
| explicit_decimal_labels_reopen_with_proven_start_override.log | dad5c65c4e04ad2b12dc2077818e5018e3eb15bc5ab514a2df78f1076b17840b |
