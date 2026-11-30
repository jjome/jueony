# R04·R05 구조 경계 구현 노트 (2026-12-01)

브랜치 `claude/arch-facade-ad73ad`, 기준 `e9481b385`. 구현만 했다. `cargo` 빌드·체크·테스트, 래퍼 준비 스크립트, Windows GUI 시험은 실행하지 않았다. 아래 코드는 기존 선언을 Grep·Read로 대조해 작성했고 컴파일 여부는 합본 빌드에서 확인해야 한다. 완료 판정과 상태표 갱신은 통합 담당 몫이다.

새 파일 두 개에 어댑터 진입점을 모았다. 기존 파일은 호출부 교체만 했고 이동·재정렬·포맷 변경은 없다.

- `apps/editor-native/src/adapters/protected_format.rs` — 암호 보호 문서의 형식 바이트 (`crate::adapters::protected_format`, Windows 전용)
- `apps/editor-native/src/adapters/engine_calls.rs` — host·서비스·앱 모듈이 직접 부르던 래퍼 호출 (`crate::adapters::engine_calls`, `impl RhwpWrap` 추가 블록)

## R05 (NR-17) 파일 저장과 복구 유스케이스 분리

옮기기 전 `adapters/file_storage.rs`의 제품 코드는 `rhwp_wrap::`를 직접 불러 암호 검증·재인코딩·쪽 투영을 했다. 지금은 형식 바이트를 `protected_format`에 요청하고, 파일 어댑터는 바인딩·원본 지문 확인·검증 게시·게시 뒤 읽기 확인과 개정만 맡는다. `file_storage.rs`에 남은 `rhwp_wrap::` 12곳은 모두 `#[cfg(test)]` 시료 생성과 대조다.

| 커밋 | 옮긴 경계 지점 | 바꾼 파일 |
| --- | --- | --- |
| `0290e8eca` | 암호 검증 (`verify_current_password`, 재인증) | `protected_format.rs`(신규), `file_storage.rs`, `rhwp_wrap.rs`(모듈 선언) |
| `fb722d5e6` | 암호 변경 암호문 생성 (`change_password_with`) | `protected_format.rs`, `file_storage.rs` |
| `1b853a332` | 암호 없는 사본 평문 인코딩 (`publish_approved`) | `protected_format.rs`, `file_storage.rs` |
| `dcf8a336f` | 보호 문서 쪽 수·쪽 투영. `ProtectedFirstPage`가 래퍼 `Page`·`PageTextRun` 대신 Jueony `PageTextRun`을 받는다 | `protected_format.rs`, `file_storage.rs`, `protected_page.rs` |
| `5b84fcf4c` | 보호 사본 편집 세션의 인증 본문 (`ProtectedCopyEditSession.document`) | `protected_format.rs`, `file_storage.rs` |
| `6e9ed4df4` | host의 암호 사본 인코딩 (`export_password_protected_copy`) | `protected_format.rs`, `host.rs` |
| `d1e59449f` | host의 보호 문서 판별 (`prepare_file_open`) | `protected_format.rs`, `host.rs` |

실패 구별은 옮기기 전과 같다. 형식 바이트 단계의 실패는 `FileError::Document(DocumentError)`, 디스크 단계는 `WriteFailed`·`PermissionDenied`·`ExternalChange`·`TargetExists`·`NotFound`·`AtomicSaveUnavailable`, 게시 뒤 읽기 확인 실패는 `OutcomeUnknown`이다. 형식 바이트 단계가 실패하면 게시할 바이트가 없으므로 현재 파일에 닿지 않는다. 공개 함수의 이름과 시그니처는 바꾸지 않았다.

`recovery.rs`와 `adapters/recovery_store.rs`에는 원래 래퍼 직접 호출이 없어 손대지 않았다. 복구 스냅샷은 `Jueony::encode_document`로 바이트를 받는다.

## R04 (NR-03) Document facade와 rhwp adapter 분리

| 커밋 | 옮긴 경계 지점 | 바꾼 파일 |
| --- | --- | --- |
| `09cc05ec0` | 빈 머리말·꼬리말 검토 사본 인코딩 | `engine_calls.rs`(신규), `rhwp_wrap.rs`(모듈 선언), `host.rs` |
| `a76bd2777` | 기본값을 적용한 새 문서 생성 (`BlankTemplate`) | `engine_calls.rs`, `rhwp_wrap.rs`, `host.rs` |
| `f08019e74` | 새 문서 기본 글꼴 조회·검증·내보내기·가져오기 4곳 | `engine_calls.rs`, `view_preferences.rs` |
| `572262921` | 쪽·용지 붙이기 승인 근거 (`BodyPagePaperPastePlan`) | `engine_calls.rs`, `editing.rs`, `host.rs`, `jueony.rs` |
| `9822302eb` | PNG 쪽 추가 원본 (`PngBodyPageSource`) | `engine_calls.rs`, `editing.rs`, `host.rs`, `jueony.rs` |
| `e2a217390` | PNG 쪽 전송 근거 (`PngBodyPageTransfer`). `Editing::append_png_page_with`를 `append_png_page_transfer`로 바꿨다 | `engine_calls.rs`, `editing.rs`, `host.rs`, `jueony.rs` |
| `f0940167c` | Windows 앱의 셀 나누기 크기 판정. 공개 함수 `supports_body_cell_subdivision_dimensions` 추가 | `engine_calls.rs`, `lib.rs`, `agent_cell_subdivision.rs`, `window_table_cell_size.rs` |
| `66458d180` | 본문 범위 글자·구역 간 읽기 투영 | `engine_calls.rs`, `host.rs` |
| `51dd00898` | 본문 줄 범위·보이는 줄 끝·뷰포트 줄 | `engine_calls.rs`, `host.rs` |
| `c8b18d44b` | 구역 나누기·합치기 지문 | `engine_calls.rs`, `host.rs` |
| `830f167f6` | 굵기 복사 서식 일치 2종, 쪽 용지 원본 문단 | `engine_calls.rs`, `host.rs` |
| `af750347b` | `PreparedPlainFile`과 그룹 글상자 사전 검사 사본을 엔진 계약 타입으로 표기 | `host.rs` |

공개 파사드 `jueony.rs`의 승인 미리보기 구조체 세 개는 이제 래퍼 타입을 필드로 갖지 않는다. `view_preferences.rs`, `protected_page.rs`, `agent_cell_subdivision.rs`에는 `rhwp_wrap::`가 남지 않았다. `host.rs`의 직접 참조는 50곳에서 9곳으로 줄었다. `window.rs`는 수정하지 않았다.

## 작성한 시험 (합본 빌드에서 실행할 표적)

모두 라이브러리 단위 시험이고 이번에 실행하지 않았다. Windows에서만 컴파일된다.

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --lib adapters::protected_format::tests
cargo test --manifest-path apps/editor-native/Cargo.toml --lib adapters::engine_calls::tests
```

| 시험 | 확인 내용 |
| --- | --- |
| `protection_is_reported_for_cipher_bytes_and_not_for_plain_documents_in_both_formats` | 양형식 암호 사본만 보호로 판별, 사본 인증 |
| `verification_accepts_only_the_current_password_in_both_formats` | 현재 암호만 통과, 오입력·비문서 거절 |
| `password_change_returns_new_cipher_bytes_or_a_distinct_refusal_in_both_formats` | 같은 새 암호·틀린 기존 암호 거절, 새 암호만 인증, 입력 바이트 불변 |
| `unprotected_copy_is_plain_same_format_bytes_only_after_authentication_in_both_formats` | 인증 뒤에만 평문 사본, 재열기·재인코딩 |
| `page_projection_authenticates_and_separates_a_missing_page_in_both_formats` | 쪽 수, 첫 쪽 크기, 범위 밖 쪽 `None` |
| `protected_body_replaces_only_confirmed_text_and_reencodes_under_the_password_in_both_formats` | 불일치 문구·없는 문단 거절, 교체 뒤 암호문 재인코딩과 쪽 글자 대조 |
| `blank_template_reports_fonts_and_rejects_defaults_it_cannot_take` | 빈 틀 글꼴 ID가 선언에 있음, 잘못된 글꼴 ID 거절 |

기존 회귀로 같은 경로를 다시 확인할 표적: `file_storage`의 `password_change_tests` 3건과 `protected_original_save_preserves_or_reports_uncertain_commit_in_both_formats`, `tests/native_body_page_text_copy.rs`, `tests/native_section_break.rs`, `tests/native_section_merge.rs`, `tests/native_cell_subdivision.rs`, `window_protected_open_test.rs`.

시험의 기대값 가운데 빈 문서의 쪽 수 1, 잘못된 글꼴 ID `[u16::MAX; 7]` 거절은 래퍼 구현을 읽고 추정한 값이다. 합본 빌드에서 어긋나면 시험 쪽을 고친다.

## 못 끝낸 것

R04에 남은 제품 코드의 래퍼 직접 참조다. 다른 세션이 같은 영역을 구현 중이라 충돌을 피하려고 남긴 것과 시간이 모자라 남긴 것을 구분했다.

| 남은 지점 | 위치 | 이유 |
| --- | --- | --- |
| `PortableStylePackage`가 소비자 계약에 그대로 있음 | `contracts.rs:353`, `editing.rs:265`, `host.rs`의 `import_portable_styles`·`portable_style_source_format`, `workspaces/style_gallery_preview.rs` 9곳 | NR-11 세션 두 개가 스타일 가져오기·갤러리를 수정 중 |
| 개요 번호 묶음 내보내기·가져오기의 문단 주소 | `host.rs`의 `import_paragraph_outline_binding`, `export_paragraph_outline_binding` | 같은 NR-11 영역 |
| `FlatTableForm`·`DirectStoryForm`·`ComparisonSourceTable` 반환 | `host.rs` 3곳, `jueony.rs` 3곳, `business_form_fields.rs` 5곳 | NR-23 양식 세션 영역. 양식 행 투영을 Jueony 타입으로 옮겨야 함 |
| PNG 배치 기록의 사본 검증 전체 | `png_placement_recording.rs` | 래퍼 문서를 직접 열어 대조하는 약 50줄. 시간 부족 |
| `host.rs`가 `engine_document()`로 어댑터 연관 함수를 부르는 구조 | `host.rs` 전반 | 타입 이름은 사라졌지만 host가 엔진 문서 핸들을 넘긴다. `DocumentEngine` 메서드로 올리는 일은 계약 변경이라 범위 밖으로 두었다 |
| 시험 코드의 래퍼 직접 사용 | `window_*_test.rs`, `preview_agent_header_footer.rs` 등 | 시료 생성용이라 옮기지 않았다 |

R05에서 하지 않은 것:

- 평문 원본을 암호 원본으로 바꾸는 저장과 그때의 평문 복구본 정리. [기존 판정](nr-17-r05-recovery-fence-product-scope.md)대로 복구 저장소 범위 고정이 먼저 필요하고 이번 범위가 아니다.
- 저장 순서(인코딩 → 검증 게시 → 이력)를 한 유스케이스 타입으로 묶는 일. host의 `save_document`·`save_new_file`·`save_with_automatic_history`가 같은 순서를 각자 갖고 있다. 실패 구별은 이미 `FileError`로 되어 있어 동작 차이는 없다.
- `apps/editor/native-storage-tests`는 `file_storage.rs`를 대역 타입으로 포함한다. Windows에서는 이번 변경 전부터 `crate::ProtectedFirstPage` 등으로 컴파일되지 않았고, 지금도 `crate::adapters::protected_format` 대역이 없어 같다. 비Windows 빌드에는 영향이 없다.

## 통합 때 볼 것

- 충돌 가능 공유 파일: `host.rs`(호출부 20여 곳), `jueony.rs`(구조체 필드 3줄과 접근 3줄), `domain/services/editing.rs`(끝부분 PNG·쪽 붙이기 함수 3개), `adapters/rhwp_wrap.rs`(27행 아래 모듈 선언 5줄), `lib.rs`(135행 아래 함수 1개), `view_preferences.rs`(새 문서 기본값 4곳), `adapters/file_storage.rs`.
- 다른 브랜치가 `Editing::append_png_page_with`를 새로 부르면 컴파일되지 않는다. `append_png_page_transfer`를 쓰거나 어댑터 함수를 `record_change`로 감싼다.
- 다른 브랜치가 `RhwpWrap`에 같은 이름의 연관 함수를 추가했으면 중복 정의가 된다. 이름 목록은 [계약 문서](../../../apps/editor-native/.dosa/adapters/engine_calls.md)에 있다.
- 이 worktree에는 git 사용자 설정이 없어 커밋 작성자를 명령 단위로 `Claude <noreply@anthropic.com>`으로 지정했다. 저장소 설정은 바꾸지 않았다.
