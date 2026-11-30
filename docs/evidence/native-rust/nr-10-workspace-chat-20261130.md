# Windows 작업 폴더 복사, 로컬 AI 응답 저장 및 본문 편집 검증

2026-11-30에 통합 브랜치 `codex/native-implementation-first`의 `39baf2dc7`을 기준으로 검증했다. Windows GNU Rust 1.93.1, 고정 엔진 `d92435920afca0e9`(268개 패치), 기존 오프라인 Cargo 캐시를 사용했다. `native-isolated-desktop-tests,model-loopback-tests` 기능을 켠 `jueony-editor-native` 테스트 실행 파일에서 각 표적을 `--exact --test-threads=1 --nocapture`로 단독 실행했다. ignored로 등록된 시험에는 `--ignored`를 추가했다.

## 작업 폴더 간 저장본 복사

업무 트리에서 편집 중인 HWP·HWPX 원본을 선택하고 다른 작업 폴더에 마지막 저장본을 복사했다. 새 행이 선택됐고, 사본과 원본 파일의 바이트가 일치했다. 기존 탭은 원본 파일을 가리켰고 미저장 본문과 문서 리비전이 유지됐다. 폴더·이름 선택 취소, 업무 밖 폴더, 보호 대상 및 기존 파일명 충돌에서도 원본과 목적지를 확인했다.

- `nr24_copy_saved_document_to_folder_preserves_dirty_source` 통과. 첫 실행에서 동일한 파일명이 Win32 일반 경로와 확장 경로로 다르게 표시돼, 두 경로를 모두 정규화한 후 재실행했다.
- `native_popup_displays_inherited_folder_and_only_the_direct_action` 통과. 수정 금지 상태에 따른 메뉴와 쓰기 가능한 문서의 복사 명령을 확인했다.

원시 결과는 주 작업 폴더의 `build/session-resume/run2/normal-results.json`과 `run3/normal-results.json`에 있다. 재실행한 저장본 복사 시험의 표준 출력 SHA-256은 `2c4a62131a448862fe87166a83e7767be795d1faa1c343672490363e52d57ced`다.

## 로컬 AI 응답과 채팅 저장

별도 전송 승인을 거쳐 합성 HWP·HWPX 발췌를 로컬 루프백 서버에 전달했다. 읽기 전용 원본 탭 확인 후 요청 탭으로 복귀하는 흐름도 검사했다. 응답 검토에서 채팅 저장 결정까지 같은 모달 잠금을 유지했다. 저장을 취소한 경우 업무 프로필의 파일 바이트가 같았고, 승인한 경우 해당 질문과 응답만 지정된 채팅에 기록됐다.

`native_local_reference_wire_rejects_stale_sources_and_keeps_roles_separate`가 종료 코드 0으로 통과했다. 재실행 전 시험이 원본 열기 버튼을 찾는 위치를 실제 제품의 자료 검색 창으로 수정했다. 외부 모델 계정이나 실제 사용자 문서를 쓰지 않았다. 표준 출력 SHA-256은 `79856b095bb66fb031cac0fb31ba435cfe1b3ecf3845fa04696d220724c05249`다.

## NR-10 찾기와 본문 편집

Jueony의 편집 본문에서 다음 키를 실제 Windows 메시지 루프로 검사했다. 검색 창에 입력한 키와 시간 제한이 지난 연속키가 문서 명령을 실행하지 않는 것도 확인했다.

| 키 | 확인한 동작 |
| --- | --- |
| `Ctrl+Q,F` · `Ctrl+Q,A` | 각각 찾기와 찾아 바꾸기 창을 연다. |
| `Ctrl+L` | 같은 문서에서 직전에 찾은 내용을 같은 방향으로 다시 찾는다. |
| `Ctrl+Q,L` | 현재 찾는 방향을 바꾼다. 뒤이은 `Ctrl+L`도 바꾼 방향으로 이동한다. |

위 연속키와 방향 전환을 한글 2024 공식 도움말과 대조했다. `Ctrl+F`에서 Jueony는 기존 본문 찾기 창을 열고 한글 2024의 기본 키 설정은 탐색 작업 창을 연다. 현재 컴퓨터에서 한글 2024를 직접 실행해 두 창의 동작을 비교하는 검수는 남아 있다. [한컴 단축키 일람](https://help.hancom.com/hoffice130/ko-KR/Hwp/view/toolbar/shortcut%28table%29.htm) · [다시 찾기](https://help.hancom.com/hoffice130/ko-KR/Hwp/edit/find_again.htm)

| Windows 시험 | 통과한 내용 |
| --- | --- |
| `native_find_chords_repeat_the_last_search_in_either_direction` | 찾기·바꾸기 연속키, 마지막 방향 유지, UTF-8 검색 범위와 문서 리비전 보존 |
| `scoped_cell_find_on_native_desktop` | HWP·HWPX 본문·직접 셀·중첩 셀 찾기, 강조, 바꾸기, 보호 셀 및 Undo/Redo |
| `native_point_bookmark_navigation_and_history_isolate_tabs` | 책갈피 이동과 탭 사이 이력 분리 |
| `native_word_delete_preserves_exact_body_and_cell_boundaries` · `native_f3_up_down_extends_only_proven_body_lines_in_both_formats` | 본문·셀 단어 삭제 경계와 F3 시각 줄 선택 |
| `owned_symbol_dialog_keeps_default_cancel_and_exact_unicode_selection` | 문자표의 Unicode 선택과 취소 |
| `native_html_clipboard_replaces_one_body_selection_in_both_formats` · `native_html_clipboard_preserves_unsupported_cell_and_body_span` | 합성 CF_HTML의 본문 역선택 대체 및 굵기 보존, 지원 밖 셀·여러 문단에서 원문과 선택 보존 |

### 외부 HTML 붙여넣기

2026-11-30 23:53 KST, 관리자 승인을 받은 전용 비대화형 Windows 스테이션에서 `native_private_clipboard_roundtrip`이 종료 코드 0으로 통과했다. 검증한 실행 파일은 아래 표의 보정된 합본이다. 빌드에 포함한 변경 소스 11개의 SHA-256을 커밋 `49d67f000`의 작업트리와 대조했다.

별도 프로세스가 같은 문자열 `가🚀나`를 Unicode 텍스트와 HTML 형식으로 함께 게시했다. HTML에는 🚀에만 굵기를 지정했다. 편집기에서 역방향으로 선택한 이모지 하나를 붙여넣기로 교체한 뒤, 각 형식으로 저장한 사본을 파일에서 다시 열어 글자별 굵기를 읽었다.

| 형식 | 다시 연 본문 | 글자별 굵기 | 한 번 되돌린 뒤 재열기 |
| --- | --- | --- | --- |
| HWP | `앞가🚀나` | 앞·가·나 보통, 🚀 굵게 | 원래 문단과 이모지 굵기 복원 |
| HWPX | `앞가🚀나` | 앞·가·나 보통, 🚀 굵게 | 원래 문단과 이모지 굵기 복원 |

두 형식 모두 원본 파일의 바이트가 유지됐다. 같은 실행에서 별도 프로세스와의 Unicode 복사, Unicode·HTML 잘라내기 및 본문·셀 붙여넣기도 통과했다. [이전 독립 프로세스 검증](nr-04-private-clipboard-20261130.md) · [지원 밖 입력과 실패 원복](nr-10-g119-html-paste-menu.md)

### 실행 지문

| 대상 | SHA-256 |
| --- | --- |
| 첫 합본 Windows 시험 파일 | `74e3b114cddb6e44da8417a6df53e0fa9a115499c1dc2f948b356f6040a28575` |
| 첫 합본의 일반 권한 시험 결과 | `f78dc130c5b5312c96736093281831bfeca356325531917fc8c22f9acbe71c36` |
| 복사와 AI 시험을 보정한 실행 파일 | `45ad31134dc5b681729eb1796be9cb0af544699ca47284f1614eb76da0be0367` |
| 복사와 AI 시험 재실행 결과 | `e74486ec5269766ad90efb6926444738529cd8235885dc4cddc0bf0cbe091e95` |
| 관리자 실행 결과 (`result.json`) | `2a8ea10a3b0011f398cc3746f1c6cbdaedfd1a56bcb2d90fd7aa797c54980afc` |
| HWP·HWPX 실행 로그 (`stdout.log`) | `dae37682d7be5093956a0ee98866105377cde51db563f7e1f9d85ac7e4c2ca57` |

고유 표적 12개가 모두 통과했다. 이 중 NR-10의 Windows 편집 표적은 9개다. 한글 2024 설치본을 사용한 직접 비교는 후속 검수로 남긴다.

원시 결과와 로그는 주 작업 폴더의 `build/session-resume/clipboard/clipboard-actual-9b1148ef0c4f48b3a3ee5c8957b08930/`에 있다.
