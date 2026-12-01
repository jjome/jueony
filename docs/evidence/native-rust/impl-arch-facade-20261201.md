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

## 2차 (통합 브랜치 `449666f82` 합친 뒤)

통합 담당이 1차 커밋 20개를 `claude/native-integration-20261201`에 합쳐 타입 체크를 통과시킨 뒤, 1차에 남긴 스타일·양식 타입 경계와 R05 저장 순서를 이어서 했다. 시작할 때 통합 브랜치를 합쳤다(빠른 전진). 이번에도 빌드·시험은 실행하지 않았다.

### R04 (NR-03)

| 커밋 | 옮긴 경계 지점 | 바꾼 파일 |
| --- | --- | --- |
| `c0d9089b6`, `47588861c` | 머리말·꼬리말·뿌리 각주의 이야기 서식 근거. 어댑터가 `StoryEvidence`를 바로 만든다. `StoryEvidence::from_engine`을 없앴다. `story_evidence` 모듈이 Windows 전용이라 어댑터·host 함수도 `#[cfg(windows)]`로 바꿨다 | `engine_calls.rs`, `rhwp_wrap.rs`, `host.rs`, `jueony.rs`, `story_evidence.rs` |
| `ff6590775` | N012 글자 스타일 연결·정의 변경의 공개 타입. `CharacterStyleLink`·`CharacterStyleOwnership`·`CharacterStyleLinkedRange`·`CharacterStyleDefinitionChange`·`CharacterStyleDefinitionEdit`를 Jueony 모델이 소유하고 `jueony_editor_native::`로 공개한다. 필드 이름은 래퍼와 같다 | `domain/model.rs`, `lib.rs`, `engine_calls.rs`, `domain/services/character_style_definition.rs`, `host_character_style_definition.rs`, `jueony_character_style_definition.rs`, `tests/n012_character_style_definition.rs` |
| `3412fbd0f` | 저장 SUM 비교 표. `ComparisonSumTable`·`ComparisonSumCell`·`ComparisonStoredSum` 모델 타입 | `domain/model.rs`, `engine_calls.rs`, `host.rs`, `jueony.rs`, `document_compare.rs`(2줄) |
| `27d78c6ea` | 업무 양식의 평면 표·직접 이야기. 새 `adapters/form_projection.rs`의 `TableFormProjection`·`StoryFormProjection`이 구조 근거를 숨기고 행을 `FormSourceRow`(Jueony 주소)로 준다 | `form_projection.rs`(신규), `rhwp_wrap.rs`, `host.rs`, `jueony.rs`, `business_form_fields.rs` |
| `261e431b3` | 이식 스타일 패키지. `PortableStyles`·`PortableStyleEntry`·`PortableStyleDefinition`(Windows 전용, `serde_json` 값)을 모델이 소유하고 `DocumentEngine::import_portable_styles` 계약이 이 타입을 받는다. 래퍼 패키지 조립은 어댑터 `engine_portable_styles` | `domain/model.rs`, `contracts.rs`, `rhwp_wrap.rs`, `engine_calls.rs`, `domain/services/editing.rs`, `host.rs`, `workspaces/style_gallery_preview.rs` |
| `84d69d891` | 이식 스타일 내보내기 5곳과 개요 번호 묶음 내보내기·가져오기. host가 저장 형식을 Jueony `DocumentFormat`으로 넘긴다 | `engine_calls.rs`, `host.rs` |
| `9c13df7cf` | PNG 배치 기록의 그림자 사본 검증 전체. 어댑터 `prove_inline_png_placement`가 재열기·인라인 배치·같은 형식 저장·재열기 대조를 하고 기준 앵커와 크기만 돌려준다. 지문은 같은 값으로 계산한다 | `engine_calls.rs`, `png_placement_recording.rs` |

이로써 `apps/editor-native/src`의 제품 코드에서 어댑터 밖의 `rhwp_wrap::` 직접 참조는 0곳이다. `host.rs`, `jueony.rs`, `contracts.rs`, `business_form_fields.rs`, `workspaces/style_gallery_preview.rs`, `story_evidence.rs`, `png_placement_recording.rs`와 N012 세 파일 모두 0곳이다. 남은 참조는 `#[cfg(test)]` 시험과 `*_test.rs`의 시료 생성, `tests/` 통합 시험뿐이다.

### R05 (NR-17)

| 커밋 | 내용 | 바꾼 파일 |
| --- | --- | --- |
| `b3c5319ef` | 열린 문서의 저장을 한 순서로 묶었다: ① 대상 파일 형식으로 정확한 개정 인코딩 ② 검증 파일 포트로 게시(임시 파일·flush·원본 확인·교체·읽기 확인) ③ 검증된 바이트와 영수증으로 후속 작업(이력). 새 `host_save.rs`의 `save_to_binding`·`save_to_new_file`과 `Host::save_bound_in_order`·`save_new_in_order`가 이 순서를 갖고, `save_document`·`save_document_with_history`·`save_with_automatic_history`(두 갈래)·`save_new_file`이 모두 이것을 부른다. 새 파일은 검증된 게시 뒤에만 바인딩한다 | `host_save.rs`(신규), `host.rs`, `lib.rs` |

실패 구별을 공개 타입으로 만들었다. `FileError::save_stage()`가 `SaveStage::Encode`(쓰기 전 거절: 낡은 개정, 형식 손실, 형식 불일치), `SaveStage::Disk`(게시 전 거절: 바인딩·대상·원본 변경·잠금·권한·디스크), `SaveStage::Readback`(게시됐을 수 있으나 읽기 확인 실패)을 돌려주고, `SaveStage::current_file_unchanged()`는 앞의 둘에서만 참이다. `jueony_editor_native::SaveStage`로 공개한다.

동작 차이 한 가지: `save_document_with_history`(업무 이름 붙여 저장)는 예전에 `FileBinding::save_with_history`를 직접 불러 격리 데스크톱 시험용 저장 관찰자(`observe_next_save_*`)를 건너뛰었다. 이제 다른 저장과 같은 `FileBinding::save`를 거치므로 그 기능 플래그에서는 관찰자가 업무 저장에도 적용된다. 일반 빌드의 동작은 같다. `FileBinding::save_with_history`는 이제 호출되지 않는다(기존 `#[allow(dead_code)]`).

### 2차에 작성한 시험

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --lib host::save::tests
cargo test --manifest-path apps/editor-native/Cargo.toml --test n012_character_style_definition
```

| 시험 | 확인 내용 |
| --- | --- |
| `every_file_error_names_one_save_stage` | `FileError` 12종이 세 단계 중 하나로 정해지고, 읽기 확인 단계만 현재 파일이 바뀌었을 수 있다고 답한다 |
| `refused_saves_keep_the_current_file_and_skip_the_follow_up_in_both_formats` | HWP·HWPX 각각 낡은 개정(Encode), 이미 있는 대상(Disk), 같은 바이트 교체 원본(Disk)에서 파일 바이트와 옮긴 원본이 그대로이고 후속 작업이 불리지 않음. 검증된 저장은 후속 작업에 게시된 바이트와 전후 지문을 넘김 |
| `n012_definition_edit_follows_linked_ranges_with_one_undo_in_both_formats`(기존, 타입만 교체) | 공개 타입이 Jueony 타입으로 바뀐 뒤에도 같은 기대값 |

합본에서 다시 볼 기존 회귀: `business_form` 양식 채우기 시험(`business_form.rs`, `window_form_copy_test.rs`), `document_compare`의 저장 SUM 비교, `workspaces` 스타일 갤러리·이식 스타일 가져오기 시험, `macro_replay`의 PNG 배치 기록, `recovery_process_test.rs`·`window_protected_open_test.rs`의 저장 관찰자 시험, `automatic_history.rs`·`document_history_tests.rs`의 저장·이력 시험.

## 3차 (통합 브랜치를 항목마다 합치며)

통합 담당의 3차 목록을 이어서 했다. 항목마다 시작 전에 `claude/native-integration-20261201`을 합쳤다(`dbbb2128f`, `3f9193518`, 나머지는 이미 최신). 이번에도 빌드·시험은 실행하지 않았다.

### R04 (NR-03) · host의 엔진 호출을 `DocumentEngine` 확장 계약으로

host가 `engine_document()`로 엔진 문서 핸들을 어댑터 연관 함수에 넘기던 호출을 계약 메서드로 올렸다. 긴 `DocumentEngine` 선언을 건드리지 않도록 새 `contracts_queries.rs`에 `DocumentEngine`을 상위 트레이트로 하는 세 계약을 두고, 구현은 새 `adapters/engine_queries.rs`가 기존 어댑터 함수로 위임한다. host는 `Editing::engine()`으로 주입된 엔진을 얻어 `self.engine().메서드(문서, …)`로 부른다. 편집 서비스의 어댑터 직접 호출도 `record_change` 등의 엔진 인자로 같은 계약을 부른다.

| 커밋 | 묶음 | 메서드 |
| --- | --- | --- |
| `ca53404ed` | `DocumentReads` | 본문 범위 글자·구역 간 투영·본문 가장자리 2·쪽 뒤 캐럿·A036/A038 꼬리·각주 보기 4·머리말 보기 2·SUM 비교 표·줄 범위 3·그룹 글상자 5·표 제목 배치 확인·이야기 근거 2 |
| `cc45cec2a` | `DocumentStyleReads` (연관 타입 `SumRefreshPlan`) | 저장 SUM·수식 미리보기 2·저장 수식 2·글자 스타일 연결·문단 스타일 소유자·모양 ID 2·인라인 PNG 지문·스타일 기본값 2·이식 스타일 내보내기 2·개요 번호 묶음 2 |
| `238a65b64` | `DocumentApprovals` (연관 타입 8종, 연관 상수 2종) | 구역 지문 2·굵기 복사 서식 2·용지 원본 문단·쪽 용지 붙이기 미리보기·적용·PNG 쪽 추가 2·전송 3·양식 투영 2·PNG 배치 증명·글자 스타일 정의 변경·HWP 합계 사본·HWPX 잘라내기 4·그룹 글상자 줄 교체·수식 교체·빈 이야기 검토 사본·암호 사본 인코딩, 그리고 `DocumentReads`에 새 문서 생성과 보호 판별 |
| `3660eff59`, `a30205384` | 합본에서 새로 들어온 호출 | 머리말 보기, 소유 글자 스타일 3종, 레시피 수식 교체 기록 |

PNG 배치 기록은 이제 `Jueony::prove_inline_png_placement`(crate 내부)를 거친다. 증명 값 `InlinePngPlacementProof`는 계약 쪽 타입이다. `apps/editor-native/src`의 제품 코드에서 어댑터 밖의 `RhwpWrap::함수(` 호출은 `lib.rs`의 문서 없는 판정 함수 5개뿐이다.

### R04 (NR-03) · 파일 포트 결과를 계약으로, 저장소 시험 대역 정리

| 커밋 | 내용 |
| --- | --- |
| `29667088d` | `FileError`·`SaveReceipt`·`PdfReceipt`를 새 `contracts_file.rs`로 옮겼다. `file_storage.rs`는 이를 재공개해 기존 경로가 그대로 컴파일된다. `apps/editor/native-storage-tests`의 대역 `contracts`가 같은 파일을 포함한다 |
| `c3b55e1fe` | 암호 보호 원본 세션 4종과 그 시험을 `file_storage.rs`에서 새 `adapters/protected_file.rs`로 옮겼다(Windows 전용 모듈). 바인딩에는 `read_bound_bytes`·`check_write_outcome`·`write_verified`·`take_next_save_readback`만 crate 범위로 열었다. 저장소 시험 크레이트에 `view_preferences`(지문·세대·검증 보기 원본)와 `workspaces`(이름 바꾸기 호출 모양) 대역을 넣어, 1차 노트에 적은 Windows 컴파일 불가 원인(보호 세션의 `crate::ProtectedFirstPage`·`protected_format`·`crate::open` 참조와 대역 부족)을 없앴다 |

### R05 (NR-17) · 사본 저장과 이력 복원을 저장 유스케이스로

| 커밋 | 내용 |
| --- | --- |
| `872681bd6` | `host_save.rs`에 `save_copy`를 추가했다. 단계는 새 대상(Disk) → 요구 형식(Encode) → 인코딩(Encode) → 파생 원본 보류(Disk) → 검증 게시(Disk·Readback)다. 스타일 사본 2종(보류 없음), 암호 사본(인코딩 뒤 원본 보류), HWP 합계 사본(스테이징 때 잡은 보류를 넘겨받음), 빈 이야기 검토 사본(원본에서 먼저 인코딩한 뒤 잡아 둔 보류를 넘겨받음)이 이를 거친다. 업무 이력 복원은 `save_to_binding`으로 게시하고 그 후속 값으로 파일 지문을 받는다. 오류 순서와 반환값은 옮기기 전과 같다 |

### R05 (NR-17) · 평문 원본의 암호 전환: 복구 저장소 범위 고정부터

[기존 판정](nr-17-r05-recovery-fence-product-scope.md)대로 원본의 유일한 복구 위치와 작성기 세대를 실행 계약으로 고정하는 것부터 했다. 전환 저장 자체와 평문 복구본 정리는 아래 이유로 아직 하지 않았다.

| 커밋 | 내용 |
| --- | --- |
| `606e0d0b5` | 새 `adapters/recovery_scope.rs`의 `RecoveryScopePin`. 원본 식별 `RecoveryScopeKey`(볼륨 일련번호+파일 ID, 내용 제외)는 공유 `storage.rs`의 `recovery_scope_key`와 `Jueony::recovery_scope_key`(바인딩 재확인 뒤)로 얻는다. 같은 원본을 다른 저장소로 고정하면 `Moved`, 작성기는 `publish_if_current`(공유 잠금) 안에서만 게시, `retire_writers`(배타 잠금)가 세대를 올려 이전 작성기를 `Retired`로 막는다. `foreign_drafts`는 고정 저장소 밖 초안을 센다. 고정 기록은 SHA-256으로 묶어 원자 교체로 쓴다 |
| `66e08bbab`, `991c84a8d` | `check_protected_conversion`: 현재 세대이고 루트 아래 어느 저장소에도 초안이 없을 때만 통과(`DraftsRemain(n)`). 초안 레코드에 파일 식별이 없어 어떤 초안이든 이 원본의 평문 사본일 수 있으므로 보수적으로 막는다 |

### 3차에 작성한 시험

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --lib recovery_scope::tests
cargo test --manifest-path apps/editor-native/Cargo.toml --lib host::save::tests
cargo test --manifest-path apps/editor/native-storage-tests/Cargo.toml
```

| 시험 | 확인 내용 |
| --- | --- |
| `a_file_stays_pinned_to_one_store_across_pins` | 같은 저장소 재고정은 같은 세대, 다른 저장소 `Moved`, 루트 밖·중첩 저장소 `InvalidStore`, 다른 원본은 독립 |
| `retiring_writers_refuses_every_holder_of_the_old_generation` | 세대를 올리면 이전 작성기의 게시 함수가 실행되지 않고 `Retired`, 이전 작성기는 세대도 못 올림 |
| `a_changed_pin_record_is_refused_as_corrupt` | 기록 한 바이트 변조 시 게시·재고정 모두 `Corrupt` |
| `drafts_in_other_stores_are_counted_and_the_pinned_store_is_not` | 루트·업무 저장소별 다른 저장소 초안 수 |
| `a_protected_conversion_needs_the_current_pin_and_no_draft_anywhere` | 현재 세대·초안 없음에서만 통과, 고정 저장소·다른 저장소 초안 수, 폐기 뒤 감소 |
| `the_scope_key_follows_the_bound_file_identity_in_both_formats` (Windows) | HWP·HWPX에서 같은 바인딩은 같은 키, 다른 파일은 다른 키, 같은 바이트 교체본은 `ExternalChange`, 미저장 문서는 `NoFileBinding` |
| `copy_saves_check_the_target_before_encoding_and_hold_the_source_until_publication` | 양형식 사본 단계: 형식 불일치·기존 대상은 인코딩 전 거절, 인코딩 실패·원본 변경은 대상 미생성, 인코딩 뒤 보류 순서, 성공 시 바이트·결과 |

1·2차 시험과 `file_storage`·`protected_file`로 옮긴 기존 보호 세션 시험 4건은 그대로다. 저장소 시험 크레이트의 Windows 실행은 이번이 처음이 될 수 있어, 대역 모양이 어긋나면 그 크레이트만 실패한다.

## 4차 (평문 원본의 암호 원본 전환과 평문 복구본 정리)

3차에 고정한 복구 저장소 범위 위에서, 3차 노트에 적은 순서(초안 스키마 → 전환 유스케이스 → 작성기 연결 → 재시작 정리)로 구현했다. 시작 전에 통합 브랜치를 합쳤고(`1e5482643`), 03:44 PC 비정상 종료 뒤 다시 합쳤다(`dc9108805`). 종료 직전 세 커밋은 그대로 남아 있었고 내용을 확인했다. 이번에도 빌드·시험은 실행하지 않았다.

| 커밋 | 단계 | 내용 | 바꾼 파일 |
| --- | --- | --- | --- |
| `1a6e076fe` | 초안이 원본을 기록 | 복구 레코드 스키마 6: 원본 지문(`origin`) 뒤에 원본 식별(`RecoveryScopeKey`, 볼륨 일련번호+파일 ID) 32바이트를 다이제스트에 묶어 둔다. 바인딩이 확인된 캡처에서만 기록하고, 원본 지문이 없으면 식별도 쓰지 않는다. 스키마 1~5는 그대로 읽는다. `RecoveryStore::draft_scopes`가 초안마다 식별(또는 확인 실패 사유)을 스트리밍 검증으로 돌려준다. `DraftSnapshot::source_scope` 공개 | `adapters/recovery_store.rs`, `recovery.rs` |
| `f47979270` | 고정 기록의 전환 단계 | 고정 기록 스키마 2: 단계(`Open`·`Converting`·`Protected`)와 전환 중 원본 경로를 함께 기록한다(스키마 1은 `Open`으로 읽음). `begin_conversion`(세대 올림·작성기 정지·경로 기록), `abort_conversion`, `finish_conversion`, `publish_if_current`는 `Open`에서만 게시. `conversion_survey`는 고정 저장소의 이 원본 초안만 정리 대상으로 고르고, 식별이 없거나 확인 실패한 초안과 다른 저장소의 이 원본 초안이 있으면 `DraftsRemain`. 다른 원본의 초안은 그대로 둔다. `pending_conversions`와 Windows용 `resume_protected_conversions` 추가 | `adapters/recovery_scope.rs`, `lib.rs` |
| `c99e90fc4` | 전환 유스케이스 | `Jueony::convert_to_protected_original(version, 암호, 확인, &mut 고정)`. 순서: 확인 암호 → 고정 키와 바인딩 원본 일치 → `begin_conversion` → 조사(막히면 중단·기록 되돌림) → 암호 바이트를 `save_to_binding`으로 같은 경로에 검증 게시 → 평문 문서 닫기 → 고정 저장소의 이 원본 평문 초안 삭제 → `finish_conversion`. 게시 전 거절은 전환을 되돌리고 원본·문서·초안을 그대로 둔다. 읽기 확인 실패는 `OutcomeUnknown`으로 기록을 유지해 재시작 때 판정한다. 초안 삭제나 기록 완료가 실패하면 `Unsettled`로 기록을 유지한다 | `host_protected_conversion.rs`(신규), `host.rs`, `jueony.rs`, `lib.rs` |
| `2241b2889` | 작성기 연결 | 자동 복구 작업자가 원본 식별이 있는 초안을 `RecoveryScopePin::pin` 뒤 `publish_if_current` 안에서만 게시한다. 거절되면 `RecoveryUpdate::OutOfScope`로 알리고 창(활성·보관 탭)이 이유별 안내를 띄운다: 다른 업무 창이 범위를 가진 경우, 전환 중이거나 끝난 경우 | `auto_recovery.rs`, `profile_directory.rs`(`recovery_root`), `window_recovery_session.rs`, `document_tab_session.rs` |
| `8fa45831a` | 재시작 정리 | 창 시작의 복구 선택 전에 `settle_protected_conversions`가 중단된 전환을 정리한다. 디스크 원본이 같은 식별의 암호 원본이면 고정 저장소의 평문 초안을 지우고 완료, 평문이면 전환 되돌림, 원본을 찾거나 식별할 수 없으면 기록과 초안을 그대로 두고 안내한다 | `auto_recovery.rs`, `window_recovery_session.rs` |

순서를 이렇게 둔 이유는 [기존 판정](nr-17-r05-protected-recovery-transition-2df1ec6fe.md)과 같다. 초안을 먼저 지우면 게시 실패 때 마지막 초안을 잃고, 기록 없이 게시하면 중간 종료 때 암호 원본과 평문 초안이 함께 남는다. 이번 구현은 전환 기록을 게시 전에 남기고, 재시작 때 디스크의 원본 식별과 바이트로만 판정하며, 판정할 수 없으면 아무것도 지우지 않는다.

### 4차에 작성한 시험

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --lib recovery_store::tests::scope_schema_records_the_original_identity_only_with_an_origin_in_both_formats
cargo test --manifest-path apps/editor-native/Cargo.toml --lib recovery_scope::tests
cargo test --manifest-path apps/editor-native/Cargo.toml --lib host::protected_conversion::tests
cargo test --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native auto_recovery::tests
```

| 시험 | 확인 내용 |
| --- | --- |
| `scope_schema_records_the_original_identity_only_with_an_origin_in_both_formats` | 양형식 스키마 6 기록·재읽기, 원본 지문 없는 초안은 식별 미기록, `draft_scopes` 목록, 식별 바이트 변조 시 `Corrupt` |
| `conversion_phases_refuse_writers_and_outlive_the_pin_that_set_them` | 전환 시작 뒤 이전 작성기 `Retired`, 새로 고정해도 `Converting`과 원본 경로 유지, 중복 시작·상대 경로 거절, 되돌림 뒤 게시 재개, 완료 뒤 `Protected` |
| `the_conversion_survey_attributes_drafts_by_original_identity` | 다른 원본 초안은 무시, 다른 저장소의 이 원본 초안·식별 없는 초안은 차단, 전환 중에만 삭제, 이미 지워진 초안은 성공으로 셈 |
| `a_restart_settles_interrupted_conversions_from_the_original_on_disk_in_both_formats` (Windows) | 같은 파일 ID의 암호 원본은 완료·초안 삭제, 평문 원본은 되돌림, 없는 원본은 그대로, 식별 없는 초안 보존 |
| `a_plain_original_becomes_protected_only_after_every_check_and_loses_its_plain_drafts_in_both_formats` (Windows) | 확인 암호 불일치·다른 원본 고정·식별 없는 초안·공유 잠금에서 원본·초안·문서 그대로, 성공 시 암호 원본(첫 쪽 글자 일치, 일반 열기는 보호 문서로 분기), 평문 초안 삭제, 문서 닫힘, 이후 작성기 `Protected` |
| `a_saved_original_publishes_drafts_only_in_its_pinned_recovery_store` (Windows, 실행 파일) | 고정한 업무 저장소에는 게시, 다른 저장소의 창은 `OutOfScope(Moved)`이고 그 저장소에 초안 없음 |
| `startup_keeps_drafts_and_warns_when_an_interrupted_conversion_cannot_be_settled` (Windows, 실행 파일) | 기록 없음·평문 원본은 조용히 정리, 원본이 없으면 안내 |

기존 회귀로 다시 볼 표적: `recovery_store`의 스키마 1~5 시험 전체(읽기 호환과 동반 v4 레코드), `recovery_process_test.rs`, `recovery_manager.rs`·`recovery_prompt.rs` 시험, `auto_recovery::tests`의 기존 2건, `window_recovery_preferences.rs`의 복구 창 시험.

## 5차 (화면 연결: 파일 메뉴 "원본에 암호 걸기")

4차에 남긴 화면 연결을 구현했다. 시작 전에 통합 브랜치를 합쳤다(빨리 감기 `6db17e4fb`). 이번에도 빌드·시험은 실행하지 않았다.

| 커밋 | 단계 | 내용 | 바꾼 파일 |
| --- | --- | --- | --- |
| `08243ac82` | 전환 사전 확인 | `RecoveryScopePin::conversion_check`는 아무것도 바꾸지 않는다. 고정 기록의 현재 단계를 읽어 `Converting`·`Protected`면 거절하고, 초안을 조사해 지울 평문 초안 수나 `DraftsRemain`을 돌려준다. 화면이 암호를 묻기 전에 막는 이유를 알리는 데 쓴다. 전환은 작성기를 멈춘 뒤 다시 조사한다 | `adapters/recovery_scope.rs` |
| `f78dc7822` | 미리보기의 빈 후속 문서 | `Preview::convert_to_protected_original`은 새 문서 기본값으로 빈 문서를 먼저 만들고 전환한다. 성공하면 빈 문서를 저장된 상태로 보여 주고 파일 바인딩을 버린다. 초안 정리를 마치지 못한 경우도 성공으로 본다. 거절되면 빈 문서를 닫고 평문 문서를 그대로 둔다. 엔진이 이미 닫은 문서를 다시 닫지 않도록 `activate_document`의 화면 상태 초기화를 `show_document`로 떼어 냈다(동작 변화 없음). `Preview::recovery_scope_key`를 추가했다 | `preview.rs`, `preview/protected_conversion.rs`(신규) |
| `dd99c429b` | 암호 대화상자 재사용 | `collect_original_password`는 암호 사본의 암호 쌍 대화상자를 원본용 문구("원본 암호", "암호 걸기")로 연다. 입력 검증은 같다 | `model_dialog.rs` |
| `b57f23361` | 메뉴와 창 명령 | 메뉴 ID `ProtectOriginal = 1854`를 암호 사본(1851) 아래에 두고 `document_menu.rs`의 ID 시험 목록을 갱신했다. 창 명령 `protect_original`의 흐름은 아래와 같다. 한글 명령 대응표 B128에도 새 명령을 넣었다 | `document_menu.rs`, `window_menu_dispatch.rs`(1줄), `window.rs`(1줄: 구역 선택 보기의 독립 명령), `window_document_view.rs`(모듈 선언 2줄), `window_protected_original.rs`(신규), `hangul_command_map.rs` |

새 ID 1854는 다음 번호와 겹치지 않는다.
- `MenuCommand`의 기존 번호
- 최근 문서 동적 대역 1600~1609
- N019 예약 대역 2160~2185

창 명령 `protect_original`의 흐름:
1. 입력 조합 중이거나 AI 요청이 진행 중인지 확인한다.
2. 읽기 전용 여부와 바인딩을 확인한다.
3. 이 창의 자동 복구 저장소로 범위를 고정하고 `conversion_check`로 확인한다.
4. 업무 정책 승인을 받는다(보호 원본 저장과 같은 경로).
5. 확인 대화상자를 띄운다. 기본 단추는 "아니요"다.
6. 암호 쌍을 받고 캡처가 그대로인지 다시 확인한다.
7. 업무 정책 안에서 전환한다.
8. 성공하면 다음 순서로 마무리한다.
   - 평문 문서의 보기 상태를 저장하지 않고 버린다.
   - 다른 탭이 있으면 이 탭을 닫는다.
   - 보호 문서 열기 흐름(`show_protected_file_metadata`)으로 원본을 다시 연다.

### 막히는 조건과 안내

| 조건 | 확인 시점 | 안내 요지 |
| --- | --- | --- |
| 저장되지 않은 문서·형식 불일치 | 시작 | 저장된 HWP·HWPX 문서를 열라 |
| 읽기 전용 참고 원본 탭 | 시작 | 암호를 걸 수 없다 |
| 입력 조합 중 | 시작 | 암호 사본과 같이 조용히 무시한다 |
| AI 요청 진행 중 | 시작 | 요청이 끝난 뒤 하라 |
| 원본이 바뀌었거나 없음 | 원본 식별 | 원본을 다시 열어 확인하라 |
| 자동 복구 폴더를 확인할 수 없음 | 범위 고정 | 평문 복구본이 남지 않는지 확인할 수 없어 걸지 않았다 |
| 식별 없는 초안, 다른 업무 저장소에 있는 이 원본 초안(`DraftsRemain(n)`) | 사전 확인, 전환 | 개수를 알리고, 자동 복구본 관리에서 열어 저장하거나 지운 뒤 다시 하라. 다른 업무 창의 복구본은 그 창에서 정리하라 |
| 다른 업무가 범위를 가짐(`Moved`) | 범위 고정 | 그 업무를 연 창에서 하라 |
| 전환 중(`Converting`) | 사전 확인 | 다시 시작하면 디스크 원본을 확인해 마치거나 되돌린다 |
| 이미 암호 원본(`Protected`) | 사전 확인 | 다시 열어 암호를 입력하라 |
| 업무 정책 거절 | 승인, 쓰기 | 정책이 허용하지 않거나 업무 상태를 확인할 수 없다 |
| 확인 암호 불일치 | 대화상자, 전환 | 대화상자가 먼저 막는다. 통과해도 원본은 그대로다 |
| 디스크 거절 | 전환 | 파일 오류 문구와 함께 원본·복구본이 그대로라고 알린다 |
| 저장 결과 미확인(`OutcomeUnknown`) | 전환 | 평문 문서와 복구본은 그대로다. 이 원본의 자동 복구 저장은 멈췄고, 재시작 때 판정한다 |
| 초안 정리 미완(`Unsettled`) | 전환 뒤 | 남은 수를 알리고, 재시작 때 마저 정리한다 |

### 5차에 작성한 시험

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --lib recovery_scope::tests::the_conversion_survey_attributes_drafts_by_original_identity
cargo test --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native preview::protected_conversion::tests
cargo test --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native document_menu::tests::win32_menu_ids_match_only_genuine_menu_commands
cargo test --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native hangul_command_map::tests
```

| 시험 | 확인 내용 |
| --- | --- |
| `the_conversion_survey_attributes_drafts_by_original_identity` (보강) | 사전 확인이 조사와 같은 초안 수와 `DraftsRemain`을 돌려준다. 전환이 시작된 뒤에는 같은 고정이든 새로 고정한 것이든 `Converting`이다 |
| `a_converted_original_leaves_an_unchanged_blank_view_and_a_refusal_keeps_the_plain_view` (실행 파일, 신규) | 확인 암호 불일치나 다른 버전이면 평문 문서와 바인딩이 그대로다. 성공하면 바인딩 없는 저장된 빈 문서가 보이고, 초안 1개가 지워지고, 범위는 `Protected`가 되고, 원본은 보호 문서로 열린다 |
| `win32_menu_ids_match_only_genuine_menu_commands` (갱신) | 1854가 실제 메뉴에 설치되고 `ProtectOriginal`로 해석된다 |
| `hangul_command_map::tests` (기존) | B128의 새 명령이 설치된 메뉴 명령이다 |

창 단위 데스크톱 시험은 작성하지 않았다. 세 대화상자를 차례로 대신 눌러 줄 구동기가 필요하다.
- 확인 대화상자(MessageBox)
- 암호 쌍 대화상자: 기존 `with_copy_password_driver`를 쓸 수 있다
- 다시 열 때의 보호 문서 암호 대화상자

다음 표적:
- 성공하면 탭이 하나 줄고 보호 문서 정보 창이 뜬다.
- `DraftsRemain`과 `Moved`의 안내가 뜬다.
- 취소하면 아무것도 바뀌지 않는다.

기존 회귀로 다시 볼 표적:
- `preview` 시험 전체(`activate_document` 분리)
- `window_tabs_test.rs`의 암호 사본 시험(같은 대화상자)
- `window.rs`의 `section_selection_keeps_independent_menu_commands_available`
- 파일 메뉴에서 ID를 찾는 `window_*_test.rs`(항목이 하나 늘었다)

### 업무 Git 이력의 평문 버전 (사용자 결정 필요, 구현하지 않음)

업무 작업 폴더의 문서는 저장할 때마다 업무 프로필의 문서 이력 저장소에 바이트가 버전으로 남는다. 이 저장소는 업무별 bare Git 저장소다(`document-history-gix`). 전환은 보호 원본 저장과 같은 경로를 쓰므로 이력에 새 버전을 남기지 않고, 이전 평문 버전도 지우지 않는다. 확인 대화상자는 원본이 업무 작업 폴더에 있을 때 이 점을 알린다.

| 선택지 | 하는 일 | 장점 | 비용과 위험 |
| --- | --- | --- | --- |
| A. 그대로 둔다(현재) | 경고만 한다 | 이력 열람·비교 기능이 그대로다. 구현이 없다 | 이력 저장소를 읽을 수 있으면 평문을 본다 |
| B. 전환 때 그 문서의 이력을 지운다 | 그 문서의 버전 참조를 지우고, 도달할 수 없는 객체를 정리한다(prune, repack) | 디스크의 이력에서 평문이 사라진다 | 버전이 팩 파일에 들어 있어 참조만 지우면 바이트가 남는다. 정리 중 중단을 재개할 기록이 필요하고, 다른 문서와 공유된 객체도 다뤄야 한다. 이미 만든 백업·동기화 사본은 지우지 못한다. 되돌릴 수 없다 |
| C. 이력 버전을 같은 암호로 다시 쓴다 | 평문 버전마다 암호 사본으로 바꿔 넣는다 | 이력은 남고 평문은 사라진다 | 이력 열람·비교에 암호가 필요해지고 버전 형식이 바뀐다. 버전 수만큼 인코딩한다. B와 같은 객체 정리가 필요하다 |
| D. 열람만 막는다 | 그 문서의 이력에 봉인 표시를 남기고, 화면에서 열람·비교·복원을 거절한다 | 구현이 작고 되돌릴 수 있다 | 바이트는 디스크에 남아, 화면 수준의 보호뿐이다 |
| E. 전환 때 사용자가 고른다 | 확인 대화상자에서 A·B(또는 D)를 고른다 | 사용자 의도를 따른다 | 기본값과 문구를 정해야 하고, B를 고르면 B의 위험을 그대로 안는다 |

정할 것:
- 기본 동작: A·B·D 중 무엇으로 할지
- B를 고른다면, 되돌릴 수 없는 삭제를 어떻게 확인받을지
- 업무 작업 폴더 자체가 사용자의 Git 저장소인 경우(편집기가 관리하지 않음): 안내만 할지

## 5차 뒤: 이력 복원 시험 회귀 수정

통합 시험(통합 `cb8644793`)에서 `tests/native_workspace_history_restore.rs`의 `workspace_history_restores_exact_bytes_after_explicit_approval`가 66행에서 실패했다. 형식이 틀린 버전의 복원은 거절됐지만, 그 과정에서 이력에 `before-restore-…` 버전이 하나 생겼다.

원인은 Codex의 `579db4325`(11-29)다. 이 커밋은 복원으로 현재 파일을 덮기 전에 현재 파일을 복원 전 버전으로 남기는 안전 장치를 넣었다. 그런데 그 기록이 `restore_bound_history`의 형식 확인보다 먼저 일어났다. 시험은 그 전(11-26)에 쓰였고 갱신되지 않았다. R05의 `872681bd6`은 복원 게시를 저장 유스케이스로 옮겼지만 순서는 그대로 두었으므로 원인은 아니다. 다만 고칠 곳이 R05의 복원 경로라 여기서 고쳤다. 이번에도 빌드·시험은 실행하지 않았다.

수정 내용: `restore_bound_history`를 두 단계로 나눴다(`host_save.rs`).
1. `prepare_bound_history_restore`: 편집 정책, 형식, 선택한 바이트가 문서로 열리는지를 확인한다. 아무것도 쓰지 않는다.
2. 호출 측(`workspace_history_restore.rs`)이 복원 전 버전을 기록한다.
3. `commit_bound_history_restore`: `save_to_binding`으로 게시하고 다시 바인딩한다.

host의 옛 함수는 지웠다. 다른 호출자는 없었다.

복원 계약:
- 파일을 쓰기 전에 거절된 복원은 이력을 바꾸지 않는다. 다음 경우가 모두 해당한다.
  - 오래된 선택, 업무 정책 거절
  - 외부 변경
  - 다른 프로필의 편집 정책
  - 형식 불일치
  - 열리지 않는 바이트
- 다른 바이트로 파일을 덮는 복원은 그 전에 현재 파일을 `before-restore-…` 버전으로 한 번 남긴다. 다만 가장 최근 버전이 이미 같은 바이트면 남기지 않는다. 복원이 검증되면 `restore-…` 버전을 기록한다.
- 복원 전 버전을 남긴 뒤 디스크가 게시를 거절하면, 파일은 그대로이고 복원 전 버전만 남는다. 이 버전은 현재 파일과 같은 바이트다.

시험 변경(`tests/native_workspace_history_restore.rs`):
- 형식이 틀린 복원이 거절된 직후 이력이 그대로인지 확인한다.
- 성공한 복원 뒤에는 버전이 두 개 늘고, 그중 `before-restore-` 버전이 정확히 하나이며 그 바이트가 복원 전 현재 파일과 같은지 확인한다.
- 시험이 넣는 `wrong-format` 버전을 기록하기 전에 2ms를 쉰다. 버전 시각은 ms 단위라 같은 시각이면 이름순으로 정렬되는데, 그러면 현재 파일의 자동 저장 버전이 최신이 되어 복원 전 버전이 생기지 않는다. 2ms를 쉬면 주입한 버전이 확실히 최신이 된다.

다시 볼 표적:

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --test native_workspace_history_restore
cargo test --manifest-path apps/editor-native/Cargo.toml --lib workspace_history_restore::tests
```

## 6차: 판정하지 못한 전환 기록을 사용자가 정리

4차에서 남긴 것을 구현했다. 재시작 정리가 원본을 식별하지 못한 기록(`Unresolved`)은 손으로 정리할 명령이 없었다. 시작 전에 통합 브랜치를 합쳤다(`3594763d3`, 빨리 감기). 빌드·시험은 실행하지 않았다.

- 파일 메뉴 "중단된 암호 전환 기록 정리…"(`ResolveInterruptedConversions = 1855`):
  1. 먼저 재시작과 같은 정리를 한다.
  2. 이 창의 자동 복구 저장소에서 아직 원본을 식별할 수 없는 기록을 경로, 이유, 보관 복구본 수와 함께 보여 준다.
  3. 기록마다 확인을 받아 버리거나 그대로 둔다.
- 버리기는 원본 파일과 자동 복구본을 건드리지 않는다.
  - 기록은 새 단계 `Abandoned`가 된다(고정 기록 단계 바이트 3).
  - 재시작 정리와 안내에서는 빠진다.
  - 그 원본의 작성기는 계속 거절된다(`RecoveryScopeError::Abandoned`). 그래서 같은 원본을 연 문서가 있어도 평문 초안을 다시 쓰지 않는다.
  - 새 전환은 `Abandoned`에서도 시작할 수 있다.
  - 원본을 다시 식별할 수 있게 됐으면 버리지 않고 재시작과 같이 정리한다.
- 실행 중 잠금: `begin_conversion`이 키별 `.live` 파일을 잠근다. 잠금은 완료·되돌림·포기 또는 고정이 사라질 때까지 유지된다. 재시작 정리, 목록, 버리기는 이 잠금을 잡지 못하면 그 기록을 건너뛰거나 거절한다. 그래서 다른 창이나 프로세스에서 실행 중인 전환을 건드리지 않는다. 이 동작은 재시작 정리에도 새로 적용된다.

새 공개 API(Windows):
- `unresolved_conversions`
- `discard_unresolved_conversion`
- `UnresolvedConversion`
- `ConversionResume::Discarded`
- `RecoveryScopePin::abandon_conversion`

`RecoveryStore::drafts_with_scope`(crate 내부)를 추가했다.

| 커밋 | 내용 |
| --- | --- |
| `ee82f2813` | 범위 고정: `Abandoned`, 실행 중 잠금, 목록·버리기, 재시작 정리 분리, 저장소 `drafts_with_scope`, 시험 3건 |
| `8313be94f` | 메뉴 1855, 창 명령, 시작 안내 문구에 명령 이름 추가, 작성기 거절 안내 |

시험(실행 안 함):

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --lib recovery_scope::tests
cargo test --manifest-path apps/editor-native/Cargo.toml --lib recovery_store::tests::drafts_are_attributed_to_an_original_only_by_their_verified_identity
cargo test --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native document_menu::tests::win32_menu_ids_match_only_genuine_menu_commands
```

| 시험 | 확인 내용 |
| --- | --- |
| `an_abandoned_conversion_keeps_writers_refused_and_may_begin_again` (신규) | 실행 중인 전환은 다른 고정이 포기하지 못한다. 포기하면 원본·초안은 그대로이고, 작성기는 `Abandoned`, 진행 중 목록에서 빠진다. 다시 전환을 시작하고 되돌리면 게시가 재개된다 |
| `the_user_lists_and_discards_only_unresolved_conversions_of_its_store` (Windows, 신규) | 목록은 이 저장소의 식별 불가 기록만 이유와 초안 수와 함께 보여 준다. 실행 중인 기록은 빠지고 버리기가 거절된다. 다른 저장소의 기록은 `Moved`다. 버린 기록은 재시작 정리에서 빠진다. 원본이 돌아온 기록은 버리지 않고 되돌린다 |
| `drafts_are_attributed_to_an_original_only_by_their_verified_identity` (신규), `scope_schema_…` (보강) | 저장소가 검증된 원본 식별로만 초안을 고른다 |

통합 때 볼 것:
- `ConversionResume`에 `Discarded` 갈래, `RecoveryScopePhase`·`RecoveryScopeError`에 `Abandoned` 갈래가 생겼다. 빠짐없는 `match`는 갈래를 추가해야 한다. 현재 저장소 안에는 그런 `match`가 없다.
- 공유 파일:
  - `document_menu.rs`: 3줄
  - `window_menu_dispatch.rs`: 1줄
  - `window_recovery_session.rs`: 모듈 선언 2줄
  - `auto_recovery.rs`: 안내 2곳
  - `lib.rs`: 재공개
  - `adapters/recovery_store.rs`: 함수 1개와 시험
- 남은 한계:
  - 버린 원본이 나중에 평문으로 돌아와도 자동 복구는 계속 거절된다. 그 원본에 다시 암호를 걸었다가 되돌리기 전까지 그렇다. 기록을 `Open`으로 되돌리는 명령은 없다.
  - 창 단위 데스크톱 시험은 없다.

## 7차: 참고 대화상자 시험의 업무 저장소 공유 위반(32)

통합 시험 15·16회차에서 `reference_selection_dialog::original_preview_tests::linked_two_file_dialog_does_not_publish_after_query_change_or_destroy`가 같은 방식으로 실패했다. 2198행의 `SwitchWorkspace`가 `Io(Os { code: 32 })`를 돌려줬다. 시작 전에 통합 브랜치를 합쳤다(`ae83b3e6a`). 빌드·시험은 실행하지 않았다.

원인은 우리 코드의 핸들이다.
- 연결 폴더 문서 읽기(`LinkedFolder::read_document_held_with_budget`)와 `LinkedDocumentHold`는 폴더와 모든 상위 디렉터리를 `CheckedDirectory::open`으로 연다.
- 이 함수는 디렉터리를 읽기 공유(`FILE_SHARE_READ`)로만 열었다.
- 파일을 이름 변경으로 교체하면 Windows가 대상 폴더를 쓰기로 연다. 그래서 쓰기 공유가 없는 핸들이 살아 있는 동안에는 그 폴더로의 모든 교체가 공유 위반(32)으로 실패한다.
- 시험은 업무 저장소 폴더 자체를 연결 폴더로 쓴다. 자동 새로 고침 탐침이 백그라운드에서 문서를 읽는 동안, 저장소의 스냅숏 교체(`NamedTempFile::persist`)가 이 핸들에 막혔다.
- 같은 이유로 제품에서도, 연결 폴더를 읽는 동안 다른 프로그램이 그 폴더에 임시 파일 교체 방식으로 저장하는 것이 막혔다.

수정(`linked_folders.rs`):
- `CheckedDirectory::open`이 `open_for_store`와 같은 읽기·쓰기 공유(`HELD_DIRECTORY_SHARE`)로 디렉터리를 연다.
- 디렉터리의 이름 변경과 제거는 삭제 공유를 주지 않아 계속 막힌다. 보유한 문서는 여전히 쓰기·삭제를 공유하지 않는다.
- 탐침과 대화상자 쪽 호출자와 서명은 바꾸지 않았다.
- 우리 핸들이 원인이므로 저장소 게시의 재시도는 넣지 않았다. 원인이 다른 프로세스(백신, 색인기)라면 따로 다뤄야 한다.

시험(실행 안 함):

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --lib workspaces::linked_folders::tests::a_held_linked_document_lets_the_store_in_its_folder_replace_its_snapshot
cargo test --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native reference_selection_dialog::original_preview_tests::linked_two_file_dialog_does_not_publish_after_query_change_or_destroy
```

새 시험은 업무 저장소 폴더 자체를 연결한다. 그 안의 문서를 보유한 채 업무 이름을 바꿔 스냅숏 교체가 되는지, 이웃 파일을 임시 파일 교체로 저장할 수 있는지 본다. 보유한 문서의 쓰기·이름 변경과 폴더 이름 변경이 계속 실패하는지도 함께 본다.

다시 볼 기존 표적은 보유 중 이름 변경 실패를 확인하는 시험들이다. 모두 보유한 파일이나 보유한 디렉터리 자체를 옮기므로 계속 실패해야 한다.
- `checked_path_pins_ancestors_against_rename_during_listing`
- `reference_approval.rs`, `reference_native_worker.rs`, `reference_office_selection_tests.rs`, `file_dialog/workspace_save.rs`의 해당 단언

## 8차: R04 남은 것 중 외부 환경 없이 할 수 있는 것

`docs/native-rust-migration.csv`의 R04 행 완료 기준은 "정상·잘못된 입력의 호출·오류 번역과 엔진 타입 격리"다. 새 작업은 "rhwp-wrap 공개 계약을 사용하는 DocumentEngine 어댑터와 비공개 조립"이다. 통합 브랜치(`09f0e76b7`)를 합친 뒤 이 기준과 노트를 대조해, 외부 환경이 필요 없는 빈 곳을 구현했다. 빌드·시험은 실행하지 않았다.

| 커밋 | 빈 곳 | 한 일 |
| --- | --- | --- |
| `5f2b8b947` | 레시피 확장(NR-23) 편집 서비스가 래퍼를 직접 불렀다. 래퍼 주소·위치·그림 형식을 만들고, 래퍼 오류를 번역하는 함수 두 개를 따로 두었다. `Jueony::inline_picture_pixels`도 래퍼를 직접 불렀다 | 새 어댑터 `adapters/recipe_engine_calls.rs`로 옮겼다. 사각형 오류는 공용 `edit_error`, 그림 오류는 공용 `picture_error`로 합쳤다(같은 대응). 형식·확장자·측정 오류 번역과 잘못된 입력 거절 시험 2건 |
| `6a9802629` | 어댑터 번역 함수 대부분에 직접 시험이 없었다 | 래퍼 오류 18종의 모든 갈래를 대응표 시험으로 고정했다. 열기·인코딩 번역은 이름 있는 함수로 꺼냈고, 암호 보호 형식 어댑터의 같은 번역은 하나로 합쳤다. 계약으로 정상 바이트 재열기와 잘못된 입력 4가지를 확인한다. `engine_calls`의 PNG 쪽 옮기기·구역 경계 번역 시험 1건 |
| `4677e1f89` | 격리가 다시 깨지는 것을 막을 장치가 없었다 | `tests/native_r04_engine_isolation.rs`: `src/adapters/` 밖 제품 코드가 `rhwp_wrap::`나 `use rhwp_wrap`를 쓰면 실패한다. 시험 파일과 `#[cfg(test)]` 항목은 제외한다. 훑기 규칙 자체의 시험 1건 |

이제 R04가 덮는 것:
- 제품 코드에서 래퍼 크레이트 이름은 `src/adapters/`에만 있고, 시험이 이를 지킨다. 남은 사용은 시험 파일과 시험 모듈의 시료 생성뿐이다.
- 공개 API가 내보내는 어댑터 타입은 불투명 조각 두 개(`PlainTableFragment`, `PlainRectangleFragment`)뿐이다. `Any`나 엔진 핸들은 노출하지 않는다.
- 어댑터의 모든 오류 번역과, 계약의 정상·잘못된 입력 처리가 시험으로 고정됐다.

시험(실행 안 함):

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --test native_r04_engine_isolation
cargo test --manifest-path apps/editor-native/Cargo.toml --lib -- adapters::tests adapters::recipe_engine_calls::tests adapters::engine_calls::tests
```

남은 것:
- 편집 서비스 일부가 구체 어댑터에 묶여 있다.
  - `impl Editing<RhwpWrap>` 블록: `editing.rs`, `character_style_*.rs`, `gallery_before_save.rs`, `recipe_extension_edits.rs`
  - host·파사드 서명의 승인 근거 타입(`engine_calls::…`, `form_projection::…`)
  - 래퍼 타입이 아니라 어댑터 타입이라 격리 기준은 지킨다. 다른 엔진으로 바꾸려면 이 블록들을 계약 트레이트로 올려야 한다.
- 계약 메서드는 여전히 엔진 문서 핸들을 받는다. 문서 저장소를 계약 뒤로 숨기려면 `OpenDocument`와 이력 구조를 바꿔야 한다.
- 어댑터가 래퍼의 `#[doc(hidden)]` 공개 함수 두 개를 제품 경로에서 쓴다.
  - `a038_hwp_empty_tail`: 표 감사
  - `encode_blank_story_review_copy`: 빈 이야기 검토 사본
  - "공개 계약"만 쓰려면 래퍼 쪽에서 이 둘을 문서화된 계약으로 올리거나 대체해야 한다. 엔진 소관이라 손대지 않았다.
- AI 46종 명령 유지, 수동 이력·개정, 대상·충돌·부분 실패 적합성은 Windows 실행 증거로 확인하는 항목이다. 이번에는 다시 돌리지 않았다.

## 9차: R05 남은 것과 NR-17 항목의 ID 이름 시험

통합 브랜치(`7b9ea39ba`)를 합친 뒤 했다. 빌드·시험은 실행하지 않았다. 시험 함수 이름은 모두 항목 ID 소문자와 `_`로 시작한다. 기존 시험 이름은 바꾸지 않았다.

### R05: 게시 뒤 중단된 암호 전환의 재시작 판정

빈 곳: Windows 원자 저장은 준비 파일을 원래 이름으로 옮긴다. 그래서 게시된 원본은 새 파일 ID를 갖고, 볼륨+파일 ID로 만든 복구 범위 키와 달라진다. 암호 전환이 게시 뒤에 끊기면(비정상 종료, 읽기 확인 실패) 재시작 판정은 언제나 `Unresolved(Moved)`였다. 그래서 암호 원본 옆에 평문 초안이 남았다. 4차의 재시작 시험은 암호 바이트를 제자리에 덮어써 같은 ID를 유지했기 때문에 이 경우를 놓쳤다.

| 커밋 | 내용 |
| --- | --- |
| `badf15c93` | 전환이 암호 바이트를 먼저 인코딩하고, 게시 전에 그 SHA-256을 고정 기록에 남긴다(`expect_published`). 다이제스트가 있으면 고정 기록 스키마 3, 없으면 이전과 같은 스키마 2로 쓴다. 재시작은 원래 경로의 파일이 식별이 달라도 기록한 암호 바이트와 정확히 같으면 이 전환의 원본으로 보고 마무리한다. 되돌림과 새 시작은 다이제스트를 지운다. 문서 2건(`.dosa`) 갱신 |
| `a4494492f` | 공개 편집기로 저장 단계 시험 2건 추가 |

| 시험 | 위치 | 확인 내용 |
| --- | --- | --- |
| `r05_a_restart_finishes_a_conversion_whose_original_was_published_under_a_new_identity` | `recovery_scope` 시험, Windows | 양형식. 준비 파일을 이름 바꾸기로 게시해 새 ID를 만든다. 재시작하면 `Finished`, 평문 초안 삭제, `Protected`, 작성기 거절. 기록하지 않은 다른 암호 바이트는 `Unresolved(Moved)`, 초안 유지, 목록에 나옴. 전환을 실행하지 않는 고정은 다이제스트를 남길 수 없음 |
| `r05_a_published_digest_round_trips_and_an_aborted_conversion_drops_it` | 같은 곳 | 스키마 3 쓰기·읽기, 다이제스트 바이트 변조는 `Corrupt`, 되돌림 뒤 스키마 2·다이제스트 없음, 새 시작에도 없음 |
| `r05_an_unverified_conversion_waits_for_a_restart_that_finds_the_published_original` | `host::protected_conversion` 시험, `native-isolated-desktop-tests` | 양형식. 읽기 확인 실패는 `OutcomeUnknown`. 기록은 `Converting`, 초안 유지, 작성기 `Converting` 거절, 실행 중에는 재시작 정리가 건너뜀. 고정이 사라진 뒤(프로세스 종료) `Finished`, 초안 삭제, `Protected` |
| `r05_only_a_verified_save_reaches_history_and_every_refusal_keeps_file_history_and_draft` | `tests/r05_save_stages.rs`, Windows | 양형식 업무 자동 이력. 낡은 개정(Encode), 삭제 공유를 막는 잠금(Disk), 기존 대상(Disk)에서 각각 파일·이력·초안이 그대로. 검증된 저장만 이력 버전을 하나 더하고 그 바이트가 게시 바이트와 같음 |
| `r05_an_unverified_save_is_the_readback_stage_records_no_history_and_refuses_a_second_write` | 같은 파일, `native-isolated-desktop-tests` | 읽기 확인 실패는 `Readback`이고 `current_file_unchanged()`가 거짓. 이력 없음, 초안 유지, 같은 바인딩의 두 번째 쓰기 거절(바이트 그대로), 새 파일 저장과 다시 열기는 됨 |

이제 R05가 덮는 것: 저장 실패를 인코딩·디스크·읽기 확인 세 단계로 나누고, 앞의 둘은 현재 파일·바인딩·이력·초안을 그대로 둔다. 읽기 확인 실패는 두 번째 쓰기를 막는다. 후속 이력은 검증된 저장 뒤에만 남는다. 평문 원본의 암호 전환은 게시 뒤에 끊겨도 재시작이 원본을 알아보고 평문 초안을 지운다.

### NR-17 항목별 새 시험

| ID | 파일 | 새 시험 | 덮는 것 |
| --- | --- | --- | --- |
| R05 | 위 표 | `r05_…` 5건 | 위 표 |
| G035 | `tests/nr17_recovery_lifecycle.rs` | `g035_killed_writer_leaves_a_dirty_merged_table_draft_that_restores_without_history` (Windows) | 자식 프로세스가 바인딩된 원본의 표 첫 행을 병합하고 dirty·업무 35 메타데이터로 초안을 게시한 뒤 강제 종료된다. 부모가 점유를 얻어 병합 격자로 복원하고, 개정 0, 이력 없음, Undo 불가, 바인딩 없음을 확인한다. 원본 지문과 체크포인트 바이트는 그대로 |
| | 같은 파일 | `g035_both_formats_restore_draft_bytes_and_dirty_state_after_a_store_restart` | 저장소·편집기 재시작 뒤 병합 격자, dirty 메타데이터, 이력 없음, 바인딩 없음. 살아 있는 세션은 이력 유지. 복원본 사본이 병합으로 다시 열림 |
| | `src/auto_recovery_g035_test.rs` (실행 파일) | `g035_unsaved_merged_table_draft_reopens_only_in_its_owner_workspace` | 실제 `AutoRecovery` 작성기가 조용한 시간 뒤 소유 업무 저장소에 게시하고 업무 ID를 메타데이터에 넣는다. 다른 업무가 활성이면 초안이 안 보이고, 소유 업무에서 병합 격자로 바인딩 없이 복원 |
| N044 | `tests/nr17_recovery_lifecycle.rs` | `n044_sharing_denied_save_then_killed_writer_and_restorer_keep_the_draft_in_both_formats` (Windows) | 부모의 삭제 공유 거부 잠금으로 자식 저장이 거절되고 남는 파일 없음. 자식은 편집·이력을 유지하고 초안을 게시한 뒤 강제 종료. 복원 자식이 점유한 동안 부모는 점유 불가, 종료 뒤 점유 파일 없이 복원. 원본·체크포인트 바이트 그대로 |
| | 같은 파일 | `n044_newest_draft_is_offered_first_and_a_locked_checkpoint_survives_a_refused_update` (Windows) | 최신 초안 먼저. 체크포인트 잠금 중 갱신 거절, 바이트 유지, stage 파일 없음, 재시작에도 같은 순서. 잠금 해제 뒤 낡은 갱신 `StaleRevision`, 새 갱신은 같은 ID |
| | 같은 파일 | `n044_stale_discard_approval_keeps_the_newer_checkpoint_in_both_formats` (Windows) | 다른 작성기가 새 체크포인트를 쓰면 폐기 승인이 `DiscardChanged`. 새 체크포인트와 이웃 초안 유지. 새 승인은 대상만 지우고 옛 승인은 `Ok(false)` |
| | 같은 파일 | `n044_writer_stopped_before_replacing_keeps_the_checkpoint_and_the_same_id_retries` | 교체 전에 멈춘 작성기의 부분 stage 파일이 남아도 재시작 뒤 이전 체크포인트 유지. 같은 ID 재시도 성공·반복 무해, 낡은 개정 `StaleRevision`, 같은 개정의 다른 바이트 `VersionConflict` |
| G090 | `tests/nr17_overlap_lifecycle.rs` | `g090_blank_tail_after_object_only_tables_keeps_live_snapshot_and_repeated_saves` | G096 Unicode 시료의 후속 줄을 비우고 나눠 두 개체 전용 표 호스트 뒤에 빈 문단 둘을 만든다. 아래 공통 수명 검사와 빈 문단 두 개의 캐럿 원점 |
| G096 | 같은 파일 | `g096_single_line_overlap_survives_lock_conflict_recovery_and_restart` | 세 G096 시료에 공통 수명 검사. 후속 본문이 한 줄을 유지하고, 셀 시료의 둘째 표 첫 셀 3번 문단은 본문 3번 문단과 다른 소유자 |
| G097 | 같은 파일 | `g097_overlap_hwp_refusals_keep_files_draft_and_live_history` | 무시 처리된 Win32 실패 행렬을 저장소 안 캡션 시료로 옮겼다. 잠금, 원본·기존 파일로 다른 이름 저장, 없는 폴더(`NotFound`), 같은 바이트 교체(`ExternalChange`) 뒤 파일·폴더·배치·이력·초안 그대로. Undo·Redo 저장과 새 프로세스 재열기 |
| | 같은 파일 | `g097_hwpx_overlap_conversion_loss_refuses_before_writing_and_keeps_the_draft` | 쪽 경계 겹침 HWPX의 HWP 변환은 `ContentLoss`(Encode 단계)로 쓰기 전에 거절, 초안·기존 대상·원본 유지. 잠금 거절, HWPX 저장 반복 동일 바이트, 재열기 배치 동일 |
| G105 | 같은 파일 | `g105_caption_overlap_tail_survives_lock_conflict_recovery_and_restart` | 양·음수 캡션 시료에 공통 수명 검사. 캡션은 둘째 표 소유, 여러 줄 후속 본문, 부호에 따른 둘째 표 위치 |
| N046 | `tests/n046_paragraph_direction_files.rs` (Windows) | `n046_explicit_directions_survive_verified_saves_and_a_fresh_editor_in_both_formats` | 방향 생략·LTR·RTL이 HWP·HWPX 검증 저장, 새 편집기 재열기, 두 번째 세대에서 그대로이고 첫 쪽 배치 동일 |
| | 같은 파일 | `n046_auto_and_unknown_directions_refuse_hwp_before_writing_and_keep_hwpx` | AUTO·알 수 없는 값은 HWP 저장이 Encode 단계 `ContentLoss`로 쓰기 전 거절, 기존 대상 `TargetExists`, HWP 초안 캡처 거절, HWPX 사본은 철자 그대로 |
| | 같은 파일 | `n046_directed_draft_outlives_a_locked_source_and_its_editor` | RTL·LTR 원본을 양형식으로 열어 편집, 초안 게시, 잠금 저장 거절, 새 저장소·편집기에서 방향 유지 복원, 잠금 해제 뒤 저장, Undo 저장은 열 때 바이트 |
| | 같은 파일 | `n046_directions_reopen_in_a_new_process` | 새 프로세스가 생략·LTR·RTL 여섯 파일을 다시 열어 방향과 본문 확인 |

공통 수명 검사(G090·G096·G105): 삭제 공유 거부 잠금이 저장을 Disk 단계에서 거절하고 파일·폴더·배치·이력을 남긴다 → 원본은 새 대상이 될 수 없다 → 검증 저장은 배치를 바꾸지 않고 반복 저장이 같은 바이트 → 복구 초안이 같은 배치·바이트로 바인딩 없이 복원 → 새 편집기 재열기와 다시 저장이 같은 바이트 → 같은 바이트 교체는 `ExternalChange` → Undo 연쇄는 열 때 인코딩, Redo는 저장 바이트 → 새 프로세스가 저장 파일과 초안을 다시 열어 같은 배치·바이트. 배치는 전체 쪽과 앞 문단·후속 문단의 처음·끝 캐럿으로 비교하고 좌표를 박아 넣지 않았다.

실행 명령(실행 안 함). ID 접두사로 걸러 모든 표적을 돈다:

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml -- r05_
cargo test --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests -- r05_
cargo test --manifest-path apps/editor-native/Cargo.toml -- g035_ n044_ g090_ g096_ g097_ g105_ n046_
```

외부 환경 없이도 넣지 않은 것:
- G090의 오래된 캐시 주입(저장된 vpos 덮어쓰기와 구역 원시 스트림 비우기)은 엔진 모델을 직접 고쳐야 해서 하지 않았다. live·저장·재열기·복구·새 프로세스 배치의 일치로만 본다.
- 파일 ID(`FileIdInfo`) 대조 대신 바이트와 폴더 목록을 비교했다.
- HWP 겹침 시료의 HWPX 변환이 성공해야 하는지 거절돼야 하는지 근거를 찾지 못해 넣지 않았다.
- N044의 교체 직전 작성기 중단은 lib 전용 정지 장치 대신 남은 부분 stage 파일로 흉내 냈다. 복구 관리자 창의 점유 거절과 시작 안내는 Win32 창 흐름이라 기존 창 시험에 맡긴다.
- 한글 2024 대조(N046 한글 문단 방향 등)는 12-01 결정대로 후속이다.

확신이 낮은 단언(실패하면 시험부터 볼 곳):
- G090: 겹침 문서에서 후속 줄을 통째로 지우고 나누기가 허용되는지, 세 편집 Undo가 열 때 인코딩으로 돌아가는지, 재열기·복원 인코딩이 저장 바이트와 같은지.
- G096 셀 시료: `cell_paragraph`가 둘째 표 첫 셀 3번 문단을 읽는지(셀 0이 0행 0열이라는 가정).
- 3번 이후 문단의 `caret_rect`가 거절되지 않는지.
- G097 HWPX: 다시 저장한 HWPX도 HWP 캡처에서 `ContentLoss`인지.
- N044: 거절된 저장과 갱신이 임시·stage 파일을 남기지 않는지, 최신 먼저 순서가 수정 시각(50ms 간격)에 기대는 점, 다른 형식의 같은 개정이 `VersionConflict`인지.
- N046: HWPX `textDir` 패치를 모든 문단 모양에 넣는 방식은 `native_r10_context_boundary`와 같다. HWP 쪽 방향은 HWPX로 인코딩해 읽는다(래퍼 시험이 그 왕복을 보장).

## 10차: G068·G069·G070의 AI Agent 연결

통합 브랜치(`963dd78f1`)를 합친 뒤 했다. 빌드·시험은 실행하지 않았다. 연결은 기존 연결 항목과 같은 순서를 따른다. 모델 제안은 포트 라우터가 고른 포트로 가고, 로컬 검토와 승인 뒤 다시 확인하고, Undo 한 번으로 적용한다. 시험은 모델 단계를 주입한 포트로 돌린다. 구역 기본 탭은 `ModelJob::spawn_openai_edit_with`에 기록용 strict tool 포트를 넣고, 본문 교체는 `generate_body_tools_with`에 응답 전송 함수를 넣는다. 그 뒤 `ModelSession`의 단계 → 승인 → 적용을 창과 같은 순서로 부른다. 공용 시험 도구는 `src/preview/agent_port_harness_test.rs`다.

| 커밋 | ID | 내용 |
| --- | --- | --- |
| `05ecc120b`, `319d18ef9` | G068 | 빈 곳: 구조 편집 Agent(구역 기본 탭 등)는 적용을 먼저 기록하고 나서 쪽을 그렸다. 그리기에 실패하면 새 개정은 남고 쪽은 비었다. 본문 교체(G067)만 바뀐 문서로 쪽을 먼저 그리고 실패하면 되돌렸다. 편집 서비스에 `record_projected_change`를 추가했다. 수동 편집과 같이 편집 정책을 잡고, 바뀐 문서로 쪽을 그린 뒤에만 이력 한 건과 개정을 기록한다. 실패하면 체크포인트로 되돌려 두 이력 더미와 화면의 이전 쪽을 그대로 둔다. 구역 기본 탭 승인 적용(`apply_for_preview`, `Preview::apply_agent_section_tabs`)이 이것을 쓴다 |
| `961dc419e` | G069 | 시험만. 승인한 구역 기본 탭 변경이 보호된 업무 원본에서 수동 편집과 같이 거절되고, 복구 초안에 들어가고, 저장할 때 HWPX의 보정된 값(`tabStopVal`은 HWPUNIT, `tabStop`은 그 두 배, 미정 탭 문단에는 줄 캐시 없음)으로 쓰이는지 본다 |
| `94c4ab0dd` | G070 | 시험만. 긴 표 앞 본문을 바꾸는 승인한 Agent 편집 뒤에도 숨김 끝 문단이 표 마지막 조각의 쪽에 남는지 본다. 쪽마다 결과를 다시 조회하고, Undo·Redo·복구 초안·저장 뒤에도 같은지 확인한다 |

| ID | 새 시험 | 확인 내용 |
| --- | --- | --- |
| G068 | `g068_agent_render_failure_keeps_the_shown_page_and_both_history_stacks_in_both_formats` | 실패한 모델 호출은 아무것도 검토에 올리지 않는다. 승인된 탭 간격의 쪽 검증(캐럿 쪽과 첫 쪽 대체 두 번)을 거절하면 오류만 남는다. 개정, 쪽, 캐럿, 선택, dirty, 인코딩, 원본 파일, 두 이력 더미가 그대로다. 새 제안은 검토·승인·적용 한 번으로 개정이 하나 오르고, Undo가 이전 쪽, Redo가 새 쪽을 보인다. 사본 재열기는 새 간격 |
| | `g068_agent_approval_from_before_a_recovery_restore_is_stale_and_a_draft_needs_a_saved_source` | 원래 문서의 승인은 복구 초안을 연 뒤 `StaleDocument`다. 쪽·간격·이력은 그대로다. 저장하지 않은 초안은 다시 확인할 원본이 없어 제안을 만들지 않는다(`SourceUnavailable`). 새 이름으로 저장한 뒤에는 전체 단계로 적용된다. 복구 초안 파일은 바뀌지 않는다 |
| G069 | `g069_agent_section_tabs_save_corrected_values_through_a_protected_workspace_source_in_both_formats` | 보호된 업무 원본은 수동 변경(`ProtectedDocument`)과 승인한 변경(안내)을 모두 거절하고, 파일·이력이 그대로다. 해제 뒤 적용하면 이전 초안은 옛 간격, 새 초안은 새 간격으로 복원된다. 저장한 HWPX의 구역별 값·두 배 값·미정 탭 줄 캐시 없음, 새 편집기 재열기 간격·배치 동일, 다시 저장한 구역 XML 동일 |
| | `g069_agent_section_tabs_undo_restores_the_saved_old_values_in_both_formats` | 적용 저장 뒤 Undo 한 번으로 옛 간격과 원래 배치. 다시 저장한 HWPX의 옛 값과 재열기 |
| G070 | `g070_agent_body_edit_keeps_the_hidden_end_paragraph_on_the_table_page_in_both_formats` | 첫 구역(2쪽)과 뒤 구역(3쪽) 시료, 양형식. 보호 원본은 수동·승인 편집 모두 거절한다. 승인 적용 뒤 끝 문단은 비어 있고, 마지막 쪽(표 마지막 조각)과 모든 쪽의 표 틀이 그대로다. 보이는 쪽은 캐럿 쪽이다. Undo·Redo, 복구 초안 복원, 사본 재열기 모두 같은 배치 |
| | `g070_agent_approval_does_not_survive_a_recovery_restore_of_the_long_table_document` | 승인한 뒤 적용하기 전에 복구 초안을 열면 적용이 거절되고, 복원한 문서의 쪽·배치·이력이 그대로다 |

실행 명령(실행 안 함):

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native -- g068_agent_ g069_agent_ g070_agent_
cargo test --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native agent_review::section_tabs::tests
```

남은 것:
- 쪽과 함께 기록하는 적용은 구역 기본 탭에만 넣었다. 다른 구조 편집 Agent(구역 용지·단·줄 번호·쪽 감추기·배경·바탕쪽 선 등)는 여전히 적용을 기록한 뒤 `refresh_formatted_body`로 그린다. 그리기에 실패하면 새 개정은 남고 쪽 표시 실패 안내가 뜬다. 같은 방식으로 옮기려면 각 서비스 함수에 `record_projected_change` 판을 하나씩 더하면 된다.
- G070의 끝 문단에 캐럿을 두는 조회(`caret_rect`)는 엔진이 숨김 문단의 커서 사각형을 주는지 확인하지 못해 단언하지 않았다. 쪽별 배치로만 소유 쪽을 확인한다.
- 실제 Win32 메뉴·승인 창 흐름과 실제 모델 호출은 이번 범위 밖이다. 기존 창 시험(`native_openai_a042_section_tabs_menu`)이 메뉴 흐름을 맡는다. 창 흐름은 11차에서 추가했다.

## 11차: 통합 뒤 점검과 G068·G069·G070의 Win32 창 시험

통합 브랜치(`222229d42`)를 합쳤다(빠른 전진, 10차 커밋 포함). 빌드·시험은 실행하지 않았다.

통합 뒤 점검: 10차에서 바꾼 함수(`record_projected_change`, `set_section_default_tab_spacing_projected`, `set_section_default_tab_spacing_for_preview` 두 곳, `ApprovedSectionTabs::apply_for_preview`·`checked`, `Preview::apply_agent_section_tabs(_with)`)와 시험이 쓰는 API를 다시 읽었다. 그대로 남아 있었다. `ModelJob::spawn_openai_edit_with`, `ModelSession::prepare_section_tabs`·`prepare_document_review`·`resolve_document_review`·`apply_document_review`, `ReviewApplication`, `OpenAiEditRequest::SectionTabs`, `ModelOutput::OpenAiSectionTabs`의 서명도 바뀌지 않았다. 통합에서 새로 들어온 구조 편집 Agent(구역 배치 `apply_agent_section_layout` 등)는 여전히 기록 뒤에 `refresh_formatted_body`로 그린다. 다른 세션의 소관이라 손대지 않았다. 고칠 것은 없었다.

| 커밋 | ID | 새 창 시험 | 메뉴와 확인 내용 |
| --- | --- | --- | --- |
| `91f5b2d21` | G068 | `g068_agent_window_section_tabs_failed_render_keeps_the_page_then_applies_and_undoes_in_both_formats` | "OpenAI 현재 구역 기본 탭 간격 제안…"(1659). 간격 창에 6500, 네트워크 검토 승인, OpenAI 루프백 응답(전송 본문에 간격 없음), 변경 검토 문구(옛 간격 → 6500) 확인. 거절 한 번은 대기열·문서 그대로. 그리기 실패 주입 뒤 승인은 기록 없이 이전 쪽 유지, 안내 표시, Undo할 것 없음. 다시 승인하면 개정 하나(두 번째 전달은 무시), 사본 재열기 6500, Undo 한 번으로 옛 간격. 원본 파일 그대로 |
| `53be8baae` | G069 | `g069_agent_window_section_tabs_save_corrected_tab_values_and_undo_in_both_formats` | 같은 메뉴, 미정 탭 시료. 거절 한 번, 승인 한 번 뒤 바인딩 저장. HWPX의 구역별 `tabStopVal`(HWPUNIT)·`tabStop`(두 배)·미정 탭 줄 캐시 없음, 재열기 간격. Undo 한 번 뒤 다시 저장한 옛 값과 재열기 |
| `33102d9e0` | G070 | `g070_agent_window_rewrite_before_a_long_table_keeps_the_end_paragraph_page_in_both_formats` | AI 본문 다시 쓰기(Ctrl+Shift+R). 첫 구역·뒤 구역 긴 표 시료에서 "본문"을 골라 루프백 응답(전송 본문에 표 글자 없음). 거절 한 번은 안내와 배치 그대로. 승인 한 번은 개정 하나, 끝 문단 빈 채로 표 쪽에 남고 모든 쪽 표 틀 그대로. 사본 재열기 같은 배치, Undo 한 번으로 원래 배치 |

세 시험 모두 `on_worker_desktop`(일반 함수, 시험마다 격리 데스크톱 자식 프로세스)과 공용 `ModalWatchdog`을 쓴다. 기능 `native-isolated-desktop-tests`와 `model-loopback-tests`가 모두 켜져야 빌드된다. 무시 표시는 없다. 끝에서 각 탭을 저장해 창을 닫을 때 저장 질문이 뜨지 않게 했다.

G068의 그리기 실패는 시험 전용 스레드 지역 값 `preview::FAIL_NEXT_SECTION_TABS_RENDER`로 주입한다. 같은 기능 조건에서만 컴파일되며, 켜져 있으면 다음 구역 기본 탭 승인 적용 하나가 쪽을 그린 뒤 엔진 실패로 거절한다(`preview.rs`).

실행 명령(실행 안 함):

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --features "native-isolated-desktop-tests model-loopback-tests" --bin jueony-editor-native -- g068_agent_window_ g069_agent_window_ g070_agent_window_
```

## 교차 검토 (nr18-state 시험, 통합 `0d1c87e2d` 기준)

통합 `0d1c87e2d`를 합친 뒤, nr18-state 세션이 12-01 20시 이후 쓴 시험을 현재 제품 코드·시료와 대조했다. 빌드·시험은 실행하지 않았다. 확인한 것: 없는 메서드·서명, 잘못된 오류 갈래, 시료가 주장한 배치를 담을 수 있는지, 서로 다른 편집기 사이의 `DocumentVersion` 비교, 변수를 잡는 Win32 데스크톱 클로저, 공용 감시 누락, 기능 조건, 자식 프로세스 필터.

| 묶음 | 시험 | 판정 |
| --- | --- | --- |
| R06·G006 (`workspaces/store_state_tests.rs`, 라이브러리) | `r06_another_process_updates_one_workspace_without_overwriting_the_others`, `r06_damaged_snapshot_is_refused_and_the_store_recovers_once_the_file_is_restored`, `g006_chats_are_kept_per_workspace_and_reopen_in_a_new_process`, `g006_a_stale_chat_rename_is_refused_and_lands_after_refresh_without_losing_messages` | 통과 예상. `StaleState`·`CorruptSnapshot`·`UnsupportedSchema`·`ThreadNotInWorkspace`가 실제 반환 갈래와 같다. 자식 프로세스의 `--exact` 경로가 모듈 위치와 맞는다 |
| G116 (`view_preferences_representative_fonts_g116_tests.rs`, 라이브러리) | `g116_representative_fonts_reopen_in_a_new_process_and_stay_out_of_document_stores`, `g116_damaged_representative_fonts_are_set_aside_for_a_new_choice_and_a_newer_schema_is_kept` | 통과 예상. 문서 저장소는 읽기·쓰기·옮기기 모두 `InvalidEntry`다. 손상 파일은 한 번 옮기고 같은 손상은 같은 경로를 돌려준다. 새 판은 그대로 둔다 |
| A021 (`document_menu.rs`, `window_agent_story_creation_test.rs`) | `a021_agent_creation_menu_items_are_installed_beside_the_local_review`, `a021_agent_published_menu_proposes_reviews_and_applies_one_undoable_creation_both_formats`, `a021_agent_window_menu_declines_then_approves_and_undoes_one_creation_both_formats` | 통과 예상. 메뉴 ID·문구·순서(1865, 1866, 1669)가 표와 같다. 창 시험은 일반 함수, 공용 감시, `model-loopback-tests` 조건을 갖췄다. 열기는 더러운 탭에도 묻지 않으므로 반복 열기가 멈추지 않는다 |
| G035 (`window_agent_g035_restore_test.rs`) | `g035_agent_pending_apply_is_refused_after_a_restored_draft_replaces_the_tab`, `g035_agent_applied_edit_returns_from_its_draft_unsaved_and_without_history` | 통과 예상. 다른 편집기에서 만든 초안은 바이트로만 넘기고 버전은 같은 미리 보기 안에서만 비교한다. `recovery_snapshot`이 dirty를 기록한다. 창을 닫기 전에 사본으로 저장한다 |
| 각주 (래퍼·라이브러리·Win32) | `g099_root_footnote_continued_on_the_next_page_in_both_formats`, `g099_text_box_footnote_is_read_with_its_text_box_in_both_formats`, `g099_two_footnotes_in_one_cell_paragraph_are_read_in_order_in_both_formats`, `g099_next_cell_footnote_steps_through_one_cell_and_wraps`, `g099_text_box_footnote_selection_is_kept_per_text_box_and_restored_only_for_the_same_note`, `g099_cell_footnote_view_restores_its_selection_after_restart_in_both_formats`(+ 탐침), `g099_text_box_and_continued_footnotes_restore_after_restart_in_both_formats`(+ 탐침), Ctrl+G,N 연속키 시험 | 통과 예상. 시험 원본은 19·20차(`f45c110a3`, `5be63f476`)에서 그대로 통과했고 그 뒤 바뀌지 않았다. 두 재시작 시험은 `#[ignore]`라 22차에서는 돌지 않는다 |
| R14 (`window_legacy_model_keys.rs`) | `r14_legacy_model_keys_menu_previews_cancels_and_imports_without_replacing`(운전자 수정 `edc096f22`) | 통과 예상. 운전자는 제목·클래스·스레드가 같은 상자를 보이기 전에도 찾아 답한다. 기다림의 상한은 공용 감시가 맡는다. 남은 가져오기는 모두 미리 보기에 응답한 뒤의 경로다 |

고친 것(시험만, 커밋마다 한 건):
- `a666091ee`: `g099_cell_footnote_view_restores_its_selection_after_restart_in_both_formats`의 창에 공용 감시를 붙였다. 각주 선택 운전자에 기한이 없어, 답하지 않은 대화상자가 시험을 실패시키지 않고 멈추게 할 수 있었다.
- `778ee1b61`: `g099_text_box_and_continued_footnotes_restore_after_restart_in_both_formats`의 창에 같은 이유로 공용 감시를 붙였다.

제품 결함 의심: 없음.

## 교차 검토 2 (nr20-accounts 12-02 0시 이후, 통합 `8d35ffcbf` 기준)

통합 `8d35ffcbf`를 합친 뒤 nr20-accounts가 12-02 0시 이후 넣은 제품 수정 다섯 건과 시험 22개를 합본 코드와 대조했다. 읽기만 했고 빌드·시험은 실행하지 않았다. 확인한 것: 이름·서명, 바뀐 기본값 뒤의 모든 `StrictToolPort` 구현, 실제 오류 갈래, `set_notice`·모달 호출을 가로지르는 빌림, 변수를 잡는 Win32 클로저, 공용 감시, 기능 조건.

| 대상 | 판정 |
| --- | --- |
| `22091ec53` 기관 정책 한 번 읽기(`check_reviewed_request`)와 시험 `agent_ports::g131_policy_read_tests::g131_agent_policy_fingerprint_and_verdict_come_from_one_read_of_the_file` | 맞음. 지문과 판정이 같은 버퍼를 쓰고, 시험용 훅은 읽기 뒤·판정 앞에서 한 번 돈다. 공급자 이름 `anthropic`, 올림 종류 `prompt`·`selected_body`가 직렬화 이름과 같다. 두 경우(옛 바이트로 거절, 옛 바이트로 허용한 뒤 다음 차례 거절)가 실제 반환값과 맞는다 |
| `a781418b9` `supports_strict_tool` 기본값 `false`와 시험 `g131_agent_strict_port_that_does_not_answer_is_refused_before_any_call` | 맞음. 이 값을 묻는 곳은 `StrictTurnPort::turn`(`agent_ports.rs:499`) 하나다. `StrictTurnPort`로 도는 시험 포트(`ScriptedStrictPort`·`SharedScriptedPort`, 스타일 가져오기, `g089`, `g083` 기록기)는 모두 직접 `true`로 답한다. 답하지 않는 포트 열 개(`a047`, `n005`, 표 기하, 구역 배치, 중첩 셀·범위, `nr12` 주입 포트, `nr13` 구역 배치, `g083` 각본 포트, 이 세션의 `agent_port_harness_test`)는 `over_strict_port`의 `generate_*`로만 돌고 묻지 않으므로 영향이 없다. `Arc` 포트는 안쪽에 전달하고, OpenAI 어댑터는 도구 표로 답한다 |
| `e46447214` 거절된 Google grant 빼기와 시험 `n024_refused_grant_stops_renewal_until_the_user_connects_again`, `withdrawn_grant_keeps_the_record_and_asks_for_the_browser_again`, `n024_window_renewal_runs_once_off_thread_and_reports_a_failure_once` | 맞음. `invalid_grant`는 `ReconsentRequired`이고, 기록은 grant만 뺀 판으로 바뀐다. 그 사이 다른 창이 새로 연결했으면 `Changed`다. grant가 없는 기록은 요청을 보내기 전에 거절된다(`refresh_at`). 상태는 `Expired { renewable: false }`. 세 시험은 `#[ignore]` 루프백이다. 창 갱신 시험의 주석("한 번 알림")은 실제 경로(지난 실패를 지우고 `ReconsentRequired`로 답함)와 표현이 다르지만 단언은 성립한다 |
| `bf58c459e` 키 폴더·등록 슬롯별 갱신 상태와 시험 `n024_renewal_state_belongs_to_one_folder_and_registration` | 맞음. 전역 `RENEWING`·`RENEWAL_FAILURE`를 쓰는 곳이 남지 않았다. 잠금은 작업 스레드를 띄우거나 화면을 부를 때 쥐고 있지 않고, 끝난 항목은 지운다. 시험의 두 프로젝트 ID는 모두 유효해 슬롯이 다르다 |
| `386288f4e` 기본 초안(2310)·스타일·갤러리 가져오기(2141·2142)의 전송 정책 묶기와 도구 표 판정, 시험 `g131_agent_basic_draft_refuses_a_model_without_tool_support_before_any_send`, `g131_agent_style_and_gallery_import_refuse_a_model_without_tool_support_before_any_send` | 맞음. 정책 스냅숏 형식이 `with_transmission_policy`와 같다. 두 시험은 두 기능이 모두 켜진 실행 파일에서 `#[ignore]`로 돌고, 창이나 대화상자를 열지 않는다. 시작 경계(`InvalidInput`)와 엄격 차례(`InvalidModel`) 모두 연결 전에 거절한다 |
| `d7beced75`·`a28a8094b` NR-12 시험 수정(창 시험 7개 `{n007, n009, n010, g043, g045, g051, g052}_agent_window_*`, 단위 시험 7개 `preview::nr12_agent_tests::*`) | 맞음. 되돌리기는 같은 문서의 다음 리비전이고(`EditingService::restore`), 옛 버전으로 읽으면 `StaleVersion`이다. 적용·되돌리기 수(+1, +2, N007 +4)가 실제 기록 수와 같다. 창 시험은 일반 함수와 공용 감시를 쓰고, 미리 보기 빌림을 `menu`·`DispatchMessageW`에 걸쳐 쥐지 않는다 |

고친 것: 없음. 제품 결함 의심: 없음.

## 통합 23차 실패 수정: 복구 초안 스키마 6

통합 `59f256250`의 Win32 기능 단계에서 창 시험 8개가 공용 자식 `draft_text_box_crash_writer`의 스키마 단언(`window_table_caption_test.rs:6019`, 5를 기대)에서 실패했다. 원인은 4차(`1a6e076fe`)다. 저장된 문서의 초안은 원본 지문과 원본 식별을 함께 기록해 스키마 6으로 저장되는데, 시험은 그 전의 5를 기대했다. 제품 동작이 맞으므로 시험을 고쳤다. 통합 `9980d451e`를 합친 뒤 작업했고, 빌드·시험은 실행하지 않았다.

- `5e07d4e37`: 저장소 상수를 `pub(crate)`로 열고 `jueony_editor_native::SCOPED_DRAFT_SCHEMA`(`#[doc(hidden)]`)로 내보냈다. 작성 자식의 단언과, 같은 실행의 복원 탐침이 부르는 `assert_recovery_rejects_swapped_owner`의 단언이 숫자 대신 이 상수를 쓴다. 스키마 6에서도 글상자 선택은 본문 바로 뒤에 있으므로(원본 지문과 식별은 그 뒤) 소유자 바꿔치기 위치 계산은 그대로 맞다.
- `be890fcb9`: `recovery_process_test.rs`의 복구 작성 과정도 저장된 문서의 초안을 스키마 5로 단언하고 있어 같은 상수로 바꿨다.
- 바꾸지 않은 것: `recovery_process_test.rs:123`의 다른 업무 동반 기록 위조는 원본 지문·식별을 남긴 채 스키마 4로 바꿔 형식이 맞지 않는다. 스키마 5에서도 32바이트가 남아 같았다. 저장소는 동반 기록을 초안 ID와 메타데이터로 먼저 거르므로 시험의 기대(선택 없음)는 형식과 상관없이 성립한다. `window_table_caption_test.rs`의 v4 위조는 미연결 초안(스키마 3)에서 만들어 영향이 없다.

덧붙임: 다른 세션의 교차 검토(`f1d8505fe`)가 이 세션의 `g068_agent_render_failure_keeps_the_shown_page_and_both_history_stacks_in_both_formats`에서 적용 개정을 제안 시점 개정과 비교하도록 고쳤다. 앞선 되돌리기·다시 하기가 각각 새 개정을 만들기 때문이며, 고친 것이 맞다.

## 못 끝낸 것

R04:

| 남은 지점 | 위치 | 이유 |
| --- | --- | --- |
| 계약 메서드가 엔진 문서 핸들을 인자로 받음 | `contracts_queries.rs` | host는 이제 계약만 부르지만 여전히 엔진 문서를 꺼내 넘긴다. 문서 저장소 자체를 계약 뒤로 숨기려면 `OpenDocument`와 이력 구조를 바꿔야 해서 범위 밖으로 두었다 |
| 승인 근거의 구체 타입 이름이 host·facade 서명에 남음 | `host.rs`, `jueony.rs`의 `engine_calls::…`, `form_projection::…`, `BoundHwp*` | 연관 타입과 같은 타입이라 동작에는 차이가 없다. host가 조립 위치이므로 남겼다 |
| 시험 코드의 래퍼 직접 사용 | `window_*_test.rs` 등 | 시료 생성용 |

R05:

- 평문 원본의 암호 원본 전환은 4차에 라이브러리·자동 복구·재시작 정리까지, 5차에 파일 메뉴 명령까지 구현했다. 남은 것:
  - 업무 Git 이력. 업무 루트의 문서는 이전 평문 버전이 문서 이력 저장소에 남고, 전환은 이를 지우지 않는다. 확인 대화상자가 알리기만 한다. 사용자 결정이 필요해 구현하지 않았고, 선택지는 5차 절에 정리했다.
  - 식별 없는 초안(스키마 5 이하 기록, 제목 없는 문서, 원본 확인에 실패한 캡처)이 하나라도 있으면 전환을 막는다. 의도한 보수적 규칙이다. 5차부터 막는 이유와 개수, 정리할 곳을 안내하지만, 어떤 초안이 막는지 목록으로 보여 주는 화면은 없다. 다른 업무 저장소의 초안은 그 업무 창에서만 보인다.
  - 창 단위 데스크톱 시험. 세 대화상자를 대신 눌러 줄 구동기가 필요하다(5차 절).
  - 다른 프로세스가 복원하려고 점유한 초안도 정리 대상이면 지운다. 점유 확인을 하지 않는다.
  - 재시작 정리가 판정하지 못한 기록(`Unresolved`)은 6차에 파일 메뉴에서 버릴 수 있게 했다. 버린 원본의 자동 복구 게시는 계속 거절되고, 이를 다시 여는 명령은 없다.
  - 읽기 확인에 실패하면 파일 포트가 원래 원본을 `.jueony-save-*` 백업 폴더에 남긴다. 암호 전환에서는 이 백업이 평문 원본이고, 재시작 정리는 지우지 않는다. 지우면 사용자가 되돌릴 수단도 사라지므로 정책 결정이 필요하다(9차에 발견).
  - 일반 저장도 파일 ID를 바꾸므로 복구 범위 키가 저장마다 바뀐다. 저장 전에 다른 창이 만든 같은 원본의 평문 초안은 옛 키를 가져, 전환 조사가 다른 원본의 초안으로 보고 남긴다. 같은 파일을 여러 창에서 연 경우다. 고치려면 키를 저장 사이에 이어 가야 한다(9차에 발견).
  - 게시 뒤 다른 저장이 원본을 다시 바꾸면 기록한 다이제스트와 달라 `Unresolved`로 남는다. 6차의 사용자 정리 대상이다.
- 웹 편집기와 범위 고정 이전 네이티브 바이너리는 고정 기록을 모르므로 [기존 판정](nr-17-r05-recovery-fence-product-scope.md)의 한계가 그대로다.

## 통합 때 볼 것

- 3차 충돌 가능 공유 파일: `host.rs`(호출 60여 곳을 `self.engine().…`으로, 사본 저장 5곳, 이력 복원, `engine()` 접근자, `recovery_scope_key`), `domain/services/editing.rs`(`engine()` 접근자, 끝부분 서비스 5곳), `domain/services/character_style_definition.rs`(4곳), `domain/services/recipe_extension_edits.rs`(1곳), `contracts.rs`(모듈 선언 2묶음), `adapters/rhwp_wrap.rs`(모듈 선언), `adapters/engine_calls.rs`, `adapters/file_storage.rs`(보호 세션 약 560줄 이동, 접근자 3개), `lib.rs`(모듈 선언·재공개), `jueony.rs`(함수 2개), `png_placement_recording.rs`, `host_character_style_definition.rs`, `apps/editor/src-tauri/src/storage.rs`(함수 1개), `apps/editor/native-storage-tests/lib.rs`.
- 다른 브랜치가 새로 쓰면 컴파일되지 않는 것: `file_storage::{ProtectedFileOpen, …}` 같은 보호 세션 경로(이제 `protected_file`, crate 루트 재공개는 그대로), 어댑터의 `InlinePngPlacementProof`(이제 `crate::contracts`), 보호 세션 코드 안의 `FileBinding` 비공개 필드 접근.
- host에 어댑터 연관 함수를 새로 부르는 코드가 들어오면 컴파일은 되지만 경계가 다시 열린다. 같은 이름의 계약 메서드를 세 계약 중 하나에 추가해 부르면 된다.
- 4차 충돌 가능 공유 파일: `adapters/recovery_store.rs`(스키마 6 상수·필드·읽기·쓰기, `draft_scopes`, 시험 1건), `recovery.rs`(캡처와 `source_scope`), `adapters/recovery_scope.rs`(전면 개정), `host.rs`(모듈 선언 4줄), `jueony.rs`(함수 1개), `lib.rs`(재공개 3줄), `auto_recovery.rs`(작업자·`RecoveryUpdate`·시작 정리), `profile_directory.rs`(`recovery_root`), `window_recovery_session.rs`(안내 2곳), `document_tab_session.rs`(1곳).
- 4차에서 다른 브랜치가 새로 쓰면 컴파일되지 않는 것: `scope` 필드가 없는 `RecoverySnapshot` 리터럴, `RecoveryUpdate`를 빠짐없이 나누는 `match`(새 `OutOfScope` 갈래), 3차의 `RecoveryScopePin::check_protected_conversion`(이제 `conversion_survey`).
- 5차 충돌 가능 공유 파일:
  - `document_menu.rs`: 열거형 1줄과 주석, 파일 메뉴 1줄, ID 시험 목록 1줄
  - `window_menu_dispatch.rs`: 1줄
  - `window.rs`: 구역 선택 보기 독립 명령 목록 1줄
  - `window_document_view.rs`: 모듈 선언 2줄
  - `hangul_command_map.rs`: B128 세 줄
  - `model_dialog.rs`: 함수와 상수 추가
  - `preview.rs`: `activate_document` 분리, 모듈 선언 3줄
  - `adapters/recovery_scope.rs`: 메서드 1개, 시험 보강
- 5차에서 다른 브랜치가 주의할 것:
  - 메뉴 ID 1854를 다른 명령에 쓰면 ID 시험이 깨진다.
  - `activate_document`에 새 초기화 줄을 넣는 브랜치는 이제 `show_document`에 넣어야 한다. 그래야 전환 뒤 빈 문서에도 적용된다. 병합하면 두 함수의 경계에서 충돌이 날 수 있다.
- 5차 뒤 수정: `Host::restore_bound_history`를 지우고 `prepare_bound_history_restore`와 `commit_bound_history_restore`(`host_save.rs`)로 나눴다. 옛 함수를 부르는 브랜치는 준비 → 복원 전 버전 기록 → 게시 순서로 바꿔야 한다.
- 9차 공유 파일: `auto_recovery.rs` 끝에 시험 모듈 선언 4줄, `adapters/recovery_scope.rs`(고정 기록 스키마 3, `expect_published`, 원본 판정), `host_protected_conversion.rs`(인코딩을 저장 유스케이스 앞으로). 스키마 3 기록은 전환이 진행 중인 동안에만 생기고, 이전 바이너리는 이를 `Corrupt`로 읽어 작성기를 계속 거절한다. 새 시험 파일 4개(`tests/n046_…`, `tests/r05_…`, `tests/nr17_recovery_lifecycle.rs`, `tests/nr17_overlap_lifecycle.rs`)와 `src/auto_recovery_g035_test.rs`는 새 파일이라 충돌하지 않는다. 자식 프로세스를 쓰는 시험은 같은 시험 바이너리를 `--exact`로 다시 실행한다.
- 10차 공유 파일: `domain/services/editing.rs`(함수 2개 추가), `host.rs`·`jueony.rs`(함수 1개씩 추가), `agent_section_tabs.rs`(`apply`를 확인 단계 `checked`와 나누고 `apply_for_preview` 추가), `preview.rs`(`apply_agent_section_tabs` 본문 교체, 시험 모듈 선언 4개). `ApprovedSectionTabs::apply`의 서명과 동작은 그대로다.
- 1·2차 주의 사항도 유효하다.
- 커밋 작성자는 명령 단위로 `Claude <noreply@anthropic.com>`을 지정했다. 저장소 설정은 바꾸지 않았다.
