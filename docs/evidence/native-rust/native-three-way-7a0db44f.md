# 7a0db44f 기반 표 크기·바탕쪽 위치·배경 기록 통합

통합 기준은 `7a0db44fd2d34a26856df138eaaeaa4a2830a8cd`이고 로컬 브랜치는 `codex/jueony-parallel-03-three-way-7a0db44f`이다.

| 범위 | 입력 | 통합 |
| --- | --- | --- |
| NR-12 G123 표·셀 크기 | `1caa1108bf61f9d8f1fbb51f3dcf20df419e846f` | `ab03d3de` |
| NR-13 G057 바탕쪽 가로 위치 | `11526cf2f1f73e87ab9afbbfc982d6e58a66c4c9` | `01d73712` |
| NR-23 G088 구역 단색 배경 기록 | `ba443fc8961451590ffcfc0af84c5e98b26d8c23` | `3be70ba0` |

두 새 명령이 1573을 사용했다. 표·셀 크기는 1573을 유지하고 바탕쪽 위치는 1574로 옮겼다. 실제 Win32 메뉴 등록과 메시지 디코딩에서 두 값의 고유성을 함께 검사한다. 바탕쪽 원본 근거에 기재된 1573은 개별 후보의 ID다. Preview에서 바탕쪽 위치와 배경 기록의 각 함수와 기존 직접 배경 경로를 유지했다. 05 글자 스타일 API는 이번 통합 대상에서 제외했다.

## 재현

Rust 1.93.1 Windows GNU, 준비 ID `51a97fdb577378f1`의 고정 엔진과 로컬 캐시를 사용했다. 기준에서 엔진 패치는 바뀌지 않았다. 작업 트리 안의 별도 프로필과 임시 경로, 비활성 Win32 데스크톱과 로컬 루프백을 사용했다. 로그 폴더는 `build/rhwp-wrap/three-7a0d`다.

```powershell
$bin = 'build/rhwp-wrap/three-7a0d/editor.exe'
& $bin native_table_cell_size_modal native_date_fill_rejections native_table_fill_modals native_table_pagination_menu three_millimetre_decimals master_page_menu_edits_moves nr23_win32 win32_menu_ids_match --include-ignored --test-threads=1 --nocapture
& $bin solid_background_menu_preserves --include-ignored --test-threads=1 --nocapture
& $bin native_agent_review_queue owned_agent_review_returns_focus native_model_agent_menu_integration native_openai_rewrite_wire_integration native_version_conflict_and_insufficient_evidence native_structured_errors_preserve_document native_institution_policy_guards native_current_file_session native_document_tabs_isolate native_folderless_reference_dispatch native_dropped_reference_dispatch native_synthetic_pasted_reference_dispatch native_word_reference_dispatch native_excel_reference_dispatch native_ranked_office_reference_dispatch native_pdf_chat_model_dispatch --include-ignored --test-threads=1 --nocapture
```

표적 바이너리는 위 로그 폴더의 `build.ps1`로 현재 소스를 직접 빌드했다. Cargo에서 재현하려면 `cargo test --release --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native --no-run`으로 테스트 실행 파일을 만든 뒤 해당 실행 파일에 같은 필터를 전달한다.

PDF·Office 교차 검사는 `JUEONY_PDFTOTEXT`에 검증된 로컬 Poppler 26.07.0 실행 파일을, `JUEONY_PDF_UI_FIXTURE`에 기존 합성 `hwpx-1-2.pdf`를 지정한다. Win32 프로세스의 `PATH`에 Poppler DLL 경로를 넣는다. Poppler 실행 파일의 SHA-256은 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`다. 초기 실행에서 준비 도구 변수가 빠져 PDF가 포함된 참고 검사 두 개가 시작 단계에서 실패했다. 별도 데스크톱 정리 오류 `CloseDesktop`로 실패한 기존 배경 메뉴 회귀는 독립 프로세스에서 다시 실행했다.

## 표적 결과

| 로그 | 결과 |
| --- | --- |
| `features-final.log` | 8개 통과. G123은 두 형식에서 편집기·선택·버전·탭 변경을 거절하고, 무변경 정밀도와 취소, 40 mm, 한 번의 Undo/Redo, 별도 사본 저장·재열기를 확인했다. G121 날짜 거절 및 채우기 회귀, 제목행·쪽 나눔과 메뉴 ID도 통과했다. |
| `features-final.log` | G057은 HWP·HWPX 사본 재열기의 바탕쪽 가로 위치와 기준선, 인접 구역 렌더링, 원본 보존을 확인했다. G088 배경 기록은 양형식의 실제 승인 모달·취소, 다른 구역·기존 색상·오래된 승인 거절, 자체 Undo, 기록과 문서 재열기를 확인했다. |
| `background-standalone.log` | 1개 통과. 기존 직접 배경 메뉴의 단색·홀짝·취소·Undo/Redo 및 기존 바탕쪽과 이웃 구역 보존. |
| `cross-with-poppler.log` | 16개 통과. Agent 승인·대기열, 모델 메뉴·OpenAI 루프백, 구조화 오류, 기관 정책, 현재 파일·문서 탭, PDF·DOCX·XLSX·Office 검색·판본 충돌, 임시 파일 선택·드롭·붙여넣기. |

임시 붙여넣기는 합성 HDROP을 실제 선택 창에 전달했다. 물리 앱 사이의 클립보드와 마우스 드래그, 실계정, 독립 한컴 앱은 이번 실행에 포함되지 않았다. G057은 양쪽 공통 단일 줄의 가로 위치 범위이며 G123은 일반 본문 표의 열·행이다. G088은 구역 전체 단색을 다루며 전체 업무 메뉴 호출을 한 번에 구동하는 별도 종단간 검사는 수행하지 않았다.

## 전체 오프라인 Windows Cargo와 일반 릴리스

```powershell
$target = 'build/rhwp-wrap/native-six/cargo-target'
cargo test --release --locked --offline --jobs 3 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir $target -- --test-threads=1
cargo build --bins --release --locked --offline --jobs 3 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir $target
```

`cargo.log`의 최상위 테스트 실행 51개 합계는 통과 397, 실패 0, 무시 27이다. 공개 바탕쪽 위치 테스트와 매크로 저장소 스키마 회귀도 통과했다. `release.log`의 일반 릴리스 빌드는 성공했고 `jueony-editor-native.exe`, `jueony-doc.exe`, `jueony-workspace.exe`를 생성했다. 두 명령의 종료 코드는 `cargo-exits.log`에 0으로 기록됐다.
