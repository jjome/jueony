# ba5dc04f 네이티브 기능 통합

| 기능 | 원본 커밋 | 통합 커밋 |
| --- | --- | --- |
| 표 제목행·쪽 나눔 | `cda0fb29` | `90fc2dcb` |
| 전체 구역 용지 | `1d431cf9` | `61ff134b` |
| 그림 속성 P 키 | `52e08da0` | `0cb97823` |
| 새 문서 기본값 | `14beb172` | `ed9cab89` |
| Agent 변경 검토 | `c2d9ea20` | `8bd704f2` |
| 승인된 양식 복제 | `37b455a1` | `1f0b8321` |

스타일 사본 1530과 표 제목행 1548을 유지했다. 전체 구역 용지의 기존 후보가 1530을 사용해 1549로 옮겼고, 실제 메뉴 시험의 예상값도 갱신했다. `DocumentFileSession`의 실패한 저장·새 경로로 다시 연결하는 시험과 새 문서 기본값 시험을 모두 유지했다. 앱 포트, 래퍼, 창 배선은 여섯 기능의 개별 근거 문서와 함께 적용했다.

준비 엔진 소스 `51a97fdb577378f1`의 패치 254개와 현재 기준의 파일 해시가 모두 일치한다. 준비 Windows GNU release 라이브러리를 사용해 통합 앱 시험 실행 파일을 만들고 `native-isolated-desktop-tests`와 `model-loopback-tests`를 켰다. 별도 `LOCALAPPDATA`와 비활성 시험 데스크톱에서 아래 표적 시험 12건을 통과했다.

```powershell
$dir = 'build/rhwp-wrap/native-six'
$env:LOCALAPPDATA = (New-Item -ItemType Directory -Force "$dir/profile").FullName
& "$dir/editor.exe" --include-ignored --test-threads=1 --nocapture native_table_pagination_menu_cancels_applies_and_reopens_both_formats all_section_page_setup_menu_cancels_and_saves_both_formats native_selected_png_resize_modal_recovers_both_formats new_document_defaults_leave_open_dirty_and_recovered_documents_unchanged native_agent_review_queue_integration native_business_form_menu_saves_only_approved_new_paths native_style_export_save_dialog_and_import_roundtrip native_body_footnote_modal_restores_owner_and_caret_in_both_formats native_current_file_session_preserves_failed_saves_and_rebinds_both_formats native_document_tabs_isolate_document_state native_institution_policy_guards_model_menu_dispatch win32_menu_ids_match_only_genuine_menu_commands
```

표적 로그는 `build/rhwp-wrap/native-six/win32-final.log`다. 첫 실행에서는 전체 구역 용지 시험의 이전 ID 기대값으로 한 건이 실패했다. 최종 로그는 기대값 수정과 기관 정책 기능 추가 뒤의 실행이다. 독립 한컴 한글과 실제 기관 환경은 이 실행 범위에 포함되지 않는다.

공개 편집 포트의 양형식 원자적 적용과 다단 구역 거절 시험 `whole_document_setup_is_one_edit_and_rejects_changes_to_multicolumn_sections`도 통과했다. 로그는 `build/rhwp-wrap/native-six/page-setup-host.log`다.

격리 Cargo 홈, 타깃, 임시 프로필 및 임시 파일 경로에서 전체 편집기 릴리스 시험을 실행했다. 첫 기본 병렬 실행은 기존 다단·구역 합치기 시험의 창 클래스 충돌 `0x80070582`로 멈췄다. 단일 시험 스레드의 샌드박스 실행에서는 해당 시험이 통과했으나 합성 NTFS ACL 거절이 오류 5를 돌려주지 않았다. 실제 Windows ACL을 적용할 수 있는 권한으로 임시 경로를 분리해 같은 단일 스레드 명령을 실행했고, 모든 기본 시험 대상과 문서 시험이 성공했다. 자체적으로 무시된 시험은 기본 항목에 산입하지 않았다.

원본 로그는 `build/rhwp-wrap/native-six/cargo-full.log`, 직렬 샌드박스 로그는 `cargo-full-serial.log`, 최종 직렬 로그는 `cargo-full-native.log`다.

```powershell
cargo test --release --locked --offline --jobs 3 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/native-six/cargo-target -- --test-threads=1
```
