# bae08152 기반 표 여백·그러데이션 복귀·머리말 정렬 통합

기준은 `bae08152a8814a2d6abddb6c7e327462075d40c7`이고 브랜치는 `codex/jueony-parallel-03-three-way-bae08152`다.

| 범위 | 입력 | 통합 |
| --- | --- | --- |
| NR-12 G046 표 기본 안 여백 | `980f1bc24f898b40362569383f3e0983103ce2ff` | `20ab447e` |
| NR-13 G054 그러데이션에서 단색 또는 없음으로 복귀 | `07d49bc7a75256327829ac19a336bda786c5c7d4` | `261043f4` |
| NR-14 A023 직접 소유 머리말·꼬리말 가운데 정렬 | 구현 `d876b765`, 지정 증거 `d620a1c7ac8ac3d56323bae444d3850fe57afec4` | `f48d8e46`, `e161624d` |

기존 메뉴를 유지했다. 1582는 문단 스타일 이름 변경, 1583은 표 기본 안 여백, 1584·1585는 머리말·꼬리말 가운데 정렬이다. 정렬 원본 후보의 ID 두 개가 충돌해 통합 후보에서 옮겼다. 기존 삭제 1580·1581과 보기·1780대 기존 명령의 배선은 건드리지 않았다. 그러데이션 교체는 구역·홀짝의 기존 메뉴를 사용한다. 07 도형과 09 별도 변경은 이식 범위 밖이다.

## 재현 환경

준비 엔진 `51a97fdb577378f1`과 Rust 1.93.1 Windows GNU의 기존 로컬 캐시를 사용했다. `build/rhwp-wrap/three-bae0`의 `build.ps1`로 `native-isolated-desktop-tests,model-loopback-tests`를 활성화한 Win32 테스트를 만들고, `wrapper.ps1`로 두 배경 경계와 머리말·꼬리말 엔진 테스트를 직접 빌드했다. 각 Win32 그룹의 `LOCALAPPDATA`, `APPDATA`, `TEMP`는 전용 경로다. 참고 자료 검사는 합성 입력과 로컬 루프백을 사용하며 PDF에는 지문이 일치하는 로컬 Poppler 및 기존 합성 PDF를 지정했다.

```powershell
$bin = 'build/rhwp-wrap/three-bae0/editor.exe'
$flags = '--include-ignored', '--test-threads=1', '--nocapture'
& $bin native_table_default_padding native_hwpx_cell_padding native_table_cell_size_modal native_date_fill_rejections native_table_pagination_menu win32_menu_ids_match @flags
& $bin native_two_color_background_menu @flags
& $bin solid_background_menu_preserves @flags
& $bin window_inherited_story_test @flags
& $bin startup_view_modes_preserve_open_tabs_and_restart_after_backup native_document_tabs_isolate native_current_file_session @flags
& $bin native_blank_table_recipe native_background_recording_menu_round_trip native_business_form_menu_saves_only_approved_new_paths @flags
& $bin native_paragraph_style_rename native_question_reference_dispatch native_institution_policy_guards native_folderless_reference_dispatch native_dropped_reference_dispatch native_synthetic_pasted_reference_dispatch native_pdf_chat_model_dispatch native_word_reference_dispatch native_excel_reference_dispatch native_ranked_office_reference_dispatch native_version_conflict_and_insufficient_evidence native_agent_receipt_history_and_save @flags
& 'build/rhwp-wrap/three-bae0/wrapper.ps1'

$target = 'build/rhwp-wrap/native-six/cargo-target'
cargo test --release --locked --offline --jobs 3 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir $target -- --test-threads=1
cargo build --bins --release --locked --offline --jobs 3 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir $target
```

래퍼 표적 15개가 통과했다. 정확한 홀짝 상속 소유자, 잘못된 주소·복합 머리말 거절, 양형식의 문단 서식·저장·원복, 단색 포트의 그러데이션/이미지 거절과 기존 테두리 경계를 확인했다. 로그는 `build/rhwp-wrap/three-bae0/wrapper.log`다.

## 격리 Win32 실측

| 로그 | 통과 | 범위 |
| --- | ---: | --- |
| `tables.log` | 6 | 셀과 표 기본 여백의 상속·개별 보존, 줄 재배치, 취소·stale·단일 Undo/Redo와 HWPX 재열기. 기존 크기·날짜·제목행 및 메뉴 ID 회귀. |
| `gradient.log`, `solid.log` | 2 | 그러데이션의 명시적 단색 교체 및 제거, 범위·홀짝 반대쪽 보존, 기존 단색 메뉴와의 역할 차이, 두 형식 렌더링·재열기·Undo. |
| `stories.log` | 3 | 직접 선언·상속 페이지에서 동일 소유자를 확인한 가운데 정렬, HWP/HWPX 저장·Undo 및 기존 삭제·본문 포커스 유지. |
| `view.log` | 3 | 보기 백업과 재시작 복원, 현재 탭 격리, 양형식 파일 재바인딩·실패 저장. |
| `recipes.log` | 3 | 빈 표 레시피, 단색 배경 기록·실행, 업무 양식 승인과 원본 보존. |
| `cross.log` | 12 | 문단 스타일 이름 변경, 질문 검색, 기관 정책, 참고 자료 승인 및 Agent 결과 기록·Undo/Redo 회귀. |

총 29개 통과, 실패 0개다. 각 그룹 종료 코드 0은 `target-exits.log`에 기록했다. 실제 한컴 한글, 물리 입력과 앱 간 클립보드, 실사용자 프로필·키 및 외부 모델 전송은 미실행이다.

## 새 후보의 기본 Cargo와 릴리스

위 기본 기능의 오프라인 Cargo 명령은 최상위 실행 52개 합계로 통과 406, 실패 0, 무시 27이었다. 질문 검색 코퍼스 네 검사와 G073 바깥 여백 저장 회귀도 통과했다. 별도 일반 Windows 릴리스 명령으로 `jueony-editor-native.exe`, `jueony-doc.exe`, `jueony-workspace.exe`를 빌드했다. `build/rhwp-wrap/three-bae0`의 `cargo.log`, `release.log`, `cargo-exits.log`는 이 새 후보의 결과이며 두 종료 코드는 0이다.
