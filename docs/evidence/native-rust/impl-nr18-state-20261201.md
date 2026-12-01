# NR-18 상태 저장·복원 구현 노트 (G099 · R14 · N017)

기준 `e9481b385` · 브랜치 `claude/nr18-state-c7e606` · 2026-12-01. 이 노트는 구현만 기록한다. 이 worktree에는 `build/`·`upstream/`·`.tools/`가 없어 `cargo` 빌드·검사·테스트와 Windows 실행을 하지 않았다. 아래 테스트 이름은 합본 빌드에서 실행할 표적이며 **아직 한 번도 컴파일·실행되지 않았다.**

## G099 머리말·본문 각주의 소유·서식 지문과 재시작 복원

### 구현한 사용자 동작

머리말·꼬리말이나 본문 각주에서 선택한 범위를 기억했다가 다시 열 때(같은 창, 새 프로세스 모두), 이야기의 **문단별 서식**이나 **소유 본문 문단의 문맥**이 바뀌었으면 이전 선택을 적용하지 않는다. 글자가 같아도 굵기·스타일·문단 모양이 바뀐 이야기는 다른 이야기로 본다. 반대로 같은 문서를 다시 저장해 문단 레코드 번호(HWP 인스턴스 번호, HWPX 문단 ID)만 새로 매겨진 경우에는 선택을 그대로 복원한다.

- 편집 가능한 한 문단 머리말·꼬리말: 기록 생성과 복원에서 같은 증거를 계산한다. 다르면 `DocumentChanged`로 거절한다.
- 읽기 전용 두 문단 머리말·꼬리말, 본문 각주 2·3·4·5–8문단 보기: 열 때 증거를 읽어 저장 기록과 맞을 때만 처음 선택을 복원하고, 확인할 때 투영·원본과 함께 증거를 다시 대조한 뒤 기록에 묶는다.
- 한 문단 본문 각주(편집 대화상자): 기록에 증거를 넣고 복원에서 대조한다. 미주는 G099 범위 밖이라 증거를 쓰지 않는다.
- 두 문단 머리말·꼬리말 보기를 닫은 뒤 같은 탭·같은 미리 보기일 때 편집 창 포커스를 채운다(각주 보기와 같은 규칙).
- **세·네 문단 머리말·꼬리말(새 동작):** 머리말·꼬리말 편집 명령에서 세·네 문단 이야기는 이전처럼 "구조를 편집할 수 없습니다"로 끝나지 않고 읽기 전용 보기로 열린다. 엔진의 기존 양식 투영(`header_footer_form`, 완전히 그려진 평문 2–4문단과 문단별 서식 지문)을 그대로 쓴다. 확인한 정·역방향 선택을 업무·문서별 `header-paragraphs.json`/`footer-paragraphs.json`에 쪽·소유·텍스트·문단별 서식·파일 세대·이야기 증거와 함께 저장하고, 새 프로세스에서 모두 같을 때만 복원한다. 상속 쪽은 엔진 투영이 원래 선언으로 해석한다.

증거 구성과 출처 분리: 논리 소유자, 소유 본문 문단 텍스트, 이야기 각 문단의 텍스트와 서식 다이제스트(기존 `plain_style`과 같은 스타일·문단 모양·글자 모양 구간)를 SHA-256으로 묶는다. 재생성되는 문단 레코드 번호는 `GeneratedParagraphIdentities`라는 별도 형식으로만 전달하며 지문 계산과 저장 기록에 들어가지 않는다([계약](../../../apps/editor-native/.dosa/story_evidence.md)).

호환: 모든 기록의 `evidence` 필드는 `serde(default)` 선택 필드다. 이전 기록은 기존 검사만으로 복원되고 기존 스키마 번호와 필드 순서는 바꾸지 않았다. 스키마 5 문서 보기 기록에 약 120바이트가 늘어나며 크기 한도(2,048바이트) 안이다.

### 바꾼 파일

| 파일 | 내용 |
| --- | --- |
| `engine/rhwp-wrap/src/rhwp/story_evidence.rs` (새 파일) | 루트 각주·머리말·꼬리말의 문단별 서식 다이제스트, 소유 문단 텍스트, 문단 레코드 번호 읽기 |
| `engine/rhwp-wrap/src/rhwp.rs`, `engine/rhwp-wrap/src/lib.rs` | 모듈 선언·공개 형식 한 줄씩 |
| `apps/editor-native/src/story_evidence.rs` (새 파일) | `StoryEvidence`, `StoryEvidenceFingerprint`, `GeneratedParagraphIdentities` |
| `apps/editor-native/src/lib.rs` | `pub mod story_evidence;` |
| `apps/editor-native/src/adapters/rhwp_wrap.rs`, `host.rs`, `jueony.rs` | 증거 조회 경로(`root_footnote_story_evidence`, `header_footer_story_evidence`) |
| `apps/editor-native/src/footnote_view.rs` | `BodyNoteView`·`ParagraphFootnoteSelection`에 선택 필드 `evidence` |
| `apps/editor-native/src/header_footer_view_state.rs` | `TwoParagraphStorySelection`·`StoredHeaderFooterSelection`에 선택 필드 `evidence`, 세·네 문단 기록 `ParagraphStorySelection`과 저장소 |
| `apps/editor-native/src/view_preferences.rs` | 새 기록 형식 재공개 한 줄(기존 필드·스키마 변경 없음) |
| `apps/editor-native/src/preview.rs` | `Preview::story_evidence`, `Preview::paragraph_header_footer` 도우미 |
| `apps/editor-native/src/story_dialog.rs` | 세·네 문단 읽기 전용 보기 함수 |
| `apps/editor-native/src/window_document_view.rs` | 각주·머리말 보기의 증거 대조·저장, 포커스, 세·네 문단 보기 흐름 |
| `apps/editor-native/src/window.rs` | 머리말·꼬리말 편집 분기에 세·네 문단 보기 한 줄 |
| `apps/editor-native/tests/native_g099_story_evidence.rs` (새 파일) | 통합 테스트 |
| `apps/editor-native/.dosa/story_evidence.md` (새 파일) | 계약 |

### 작성한 테스트(합본 빌드 표적)

- 엔진 `rhwp-wrap`: `g099_story_evidence_rejects_other_owners_and_empty_stories`, `g099_root_footnote_formats_survive_reopening_while_record_identities_stay_apart`(ignored, `JUEONY_G099_EVIDENCE_FIXTURES`에 기존 `JUEONY_G099_EXPORT_TWO_PARAGRAPH_FOOTNOTES`·`..._FOUR_...` 내보내기 시료를 둔다)
- 앱 라이브러리: `g099_regenerated_paragraph_identities_do_not_change_the_story_fingerprint`, `g099_owner_context_text_and_each_paragraph_format_change_the_story_fingerprint`, `g099_incomplete_story_evidence_is_not_accepted`, `g099_three_and_four_paragraph_story_selection_is_bound_to_owner_page_text_and_formats`
- 통합(`--test native_g099_story_evidence`): `g099_header_format_change_with_the_same_text_rejects_the_saved_selection_in_both_formats`, `g099_root_footnote_selection_carries_story_evidence_and_reads_earlier_records_in_both_formats`
- 회귀로 다시 돌릴 기존 Win32 표적(증거 경로를 그대로 지난다): `g099_footnote_selection_restart` 계열, `g099_two_paragraph_header_footer` 계열, `g099_story_boundary` 계열, `g099_mixed_footnote` 계열, `g099_extended_footnote_selection_restarts_in_both_formats`, 상속 두 문단 머리말 시험, `native_header_footer` 통합 시험 두 건

### 못 끝낸 것과 이유

- **5문단 이상 머리말·꼬리말 선택 — 미착수.** 재사용한 엔진 양식 투영이 최대 네 문단만 받는다. 다섯 문단 이상은 기존 안내로 끝난다.
- **세·네 문단 머리말·꼬리말의 Win32 재시작 표적 — 미작성.** 세·네 문단 머리말 시료 생성기가 없어 실제 창 시험은 쓰지 않았다. 합본에서 엔진 `JUEONY_G099_EXPORT_TWO_PARAGRAPH_FIXTURES` 생성기에 문단을 더한 시료로 기존 `exercise_g099_two_paragraph_header_footer` 패턴을 따라 추가해야 한다.
- **여러 쪽 문서의 다문단 각주 — 미착수.** 엔진 투영이 한 쪽 문서의 첫 쪽만 받는다. 같은 쪽 각주 여러 개의 기록 덮어쓰기(문서당 한 슬롯)도 그대로다.
- **혼합 서식 다문단 각주 전용 시료 — 미작성.** 서식 차이를 다른 이야기로 보는 동작은 머리말 굵기 변경 통합 테스트와 지문 단위 테스트로 대신 확인하게 했다.
- **한글 2024 직접 비교 — 외부 환경 필요.**

## N017 전체 환경의 한글 기본값·저장 수명 실측

### 저장소 근거 정리

한글 2024의 값을 실제로 잰 기록은 저장소에 없다. 근거로 쓸 수 있는 것은 [계획](../../25-hangul-parity-and-state-plan.md) 88–90행이 인용한 한컴 도움말 두 가지다.

1. 환경 설정은 앱의 편집 환경 기본값으로 여러 문서에 적용된다(앱 전체 수명).
2. 새 문서 기본값은 재실행 후 유지되고 기존 문서에는 소급하지 않는다. 새 문서의 용지·스타일·개요 번호는 바탕문서와 연결된다.

[비교 문서](../../29-hangul-2024-comparison.md)와 [상태 기능 문서](../../features/13-state-and-preferences.md)의 S001–S033은 모두 한글 NOT_RUN이고, [상태 계약 표](../../editor-state-contract.csv)의 기준값은 모두 REFERENCE_PENDING이다. 이전 브라우저 편집기의 값(자동 복구 10분·10초, A4 30/30/20/15mm·함초롬바탕 10pt 등)은 그 코드 주석이 밝히듯 한글 실측이 아니므로 한글 근거로 쓰지 않았다.

### 구현한 내용

사용자 동작은 바뀌지 않는다. 근거가 있는 두 항목은 네이티브 코드가 이미 같은 수명을 쓰고 있어(새 문서 기본값은 프로필 `new-document-defaults.json`, 문서별 보기 저장소에서는 읽기·쓰기를 거절, 기존 파일 열기에는 적용하지 않음) 값을 바꾸지 않고 테스트로 고정했다.

- `environment_defaults.rs`(새 파일): 네이티브가 저장하는 환경 설정 11개의 키, 파일, 기본값, 수명, 한글 근거 상태와 측정 전이를 한 목록으로 둔다. 근거 있는 항목은 `DocumentedLifetime`, 나머지는 `NotMeasured`.
- 최근 문서 개수 상수가 이 목록의 값을 쓰도록 바꿨다(값 10 그대로).
- `jueony-workspace environment-defaults`: 목록을 JSON으로 출력한다.
- `scripts/Measure-HangulEnvironmentDefaults.ps1`(새 파일): 목록으로 측정 시트(CSV)를 새로 만들고, 실측자가 한글 2024에서 채운 시트를 `-Compare`로 네이티브 값과 대조한다. 한글 프로그램·레지스트리·바탕문서는 실행하거나 읽지 않는다(`-HangulPath`를 주면 실행 파일의 버전 정보만 읽는다).

### 실측이 필요한 목록(외부 환경 필요)

| 키 | 네이티브 기본값 · 수명 | 측정 전이 |
| --- | --- | --- |
| `view.startup` | 쪽 맞춤 · 프로필 | T05, T13 |
| `view.document` | 시작 보기 · 업무·문서별 | T04, T05 |
| `recovery.auto-save` | 켜짐·쉴 때 3초·주기 없음 · 프로필 | T05, T07 |
| `fonts.recent` | 표시·5개 · 프로필 | T01, T05 |
| `fonts.representative` | 없음 · 프로필 | T01, T05 |
| `insert.date-time-format` | date-dots · 프로필 | T01, T05 |
| `insert.common-snippets` | 없음 · 프로필 | T05, T15 |
| `style.shortcuts` | 없음 · 업무·문서별 | T03, T05 |
| `files.recent-documents` | 최대 10개 · 프로필 | T05, T09 |
| `new-document.paper`, `new-document.fonts` | 엔진 빈 문서 값 · 프로필 | T02, T03, T05(수명은 근거 있음, 한글 기본값 미측정) |

네이티브에 대응 설정이 없는 항목: 리본 탭·스타일 작업 창 표시(`jueony-editor-chrome-v1`, `jueony-style-panel`), 문단 부호·조판 부호·격자·눈금자·상황선 표시, 테마, 대화상자 기억, 창 위치·DPI, 백업 정책. 이들은 네이티브 화면이 아직 상태를 가지지 않거나 다른 세션 담당이라 목록에 넣지 않았다.

실측 절차: `pwsh scripts/Measure-HangulEnvironmentDefaults.ps1 -Executable <jueony-workspace.exe> [-HangulPath <Hwp.exe>]`로 시트를 만든 뒤, 한글 2024 설치본에서 합성 문서로 각 행의 전이를 수행해 `hangul_default_observed`·`hangul_lifetime_observed`(profile/document/window/unknown)·`observed_at`·`evidence_file`을 채우고 `-Compare <채운 시트>`로 대조한다. 차이는 목록을 고치기 전에 동등성 항목으로 기록한다.

### 작성한 테스트(합본 빌드 표적)

- `n017_settings_are_unique_and_name_a_measurement_transition`
- `n017_documented_hangul_lifetimes_match_the_native_scope`
- `n017_listed_defaults_are_the_values_the_stores_use`
- `n017_new_document_defaults_live_in_the_profile_and_reading_them_creates_nothing`
- 스크립트는 Windows PowerShell 구문 분석만 통과했다. 이 기기에는 PowerShell 7이 없어 `-Compare` 경로도 실행하지 못했다.

### 못 끝낸 것과 이유

- **한글 2024 기본값·수명 실측 — 외부 환경 필요.** 위 목록 전체. 설치본과 실측자가 있어야 한다.
- **목록 밖 화면 상태의 저장 — 미착수.** 네이티브 화면에 해당 상태가 생긴 뒤 목록에 추가한다.

## R14 기존 상태와 자격증명 호환

### 구현한 사용자 동작

이전 편집기(Node 실행기)에서 "기억"해 둔 모델 API 키를 네이티브 편집기로 가져온다.

1. **AI → 이전 편집기의 모델 키 가져오기…**를 고른다.
2. 이전 실행기의 연결 파일 `%LOCALAPPDATA%\Jueony\connections.dpapi`를 현재 Windows 계정의 DPAPI로 읽어 연결 이름과 처리 결과만 보여 준다. 키 문자열은 표시하지 않는다. 파일이 없으면 안내만 하고 아무 폴더도 만들지 않는다.
3. 가져올 키가 있으면 기본 버튼이 **취소**인 확인 창이 열린다. 승인하면 공급자별 네이티브 슬롯(`Jueony\ModelCredentials\*.dpapi`)에 네이티브 형식으로 다시 보호해 저장한다.
4. 결과를 가져온 키, 이미 있어서 그대로 둔 키, 저장하지 못한 키로 나누어 알린다. 이전 연결 파일은 수정·삭제하지 않는다.

연결별 처리 규칙은 [계약 문서](../../../apps/editor-native/.dosa/model_runtime/legacy_connections.md)의 표와 같다. 요점은 다음과 같다.

- 네이티브 슬롯에 파일이 이미 있으면(손상된 파일 포함) 덮어쓰지 않는다. 게시는 `persist_noclobber`를 쓰는 새 `CredentialStore::set_if_absent`로 하므로 승인 뒤에 다른 창이 저장한 키도 보존된다.
- 이전 연결의 주소가 공급자의 공식 호스트가 아니면(기관 중계, HTTP, 사용자 정보 포함 주소) 가져오지 않는다. 네이티브는 공식 호스트로만 전송하므로, 사용자가 다른 주소에 쓰려고 넣은 키를 공식 호스트로 보내지 않기 위해서다.
- 한 공급자에 서로 다른 키가 여러 개면 가져오지 않는다(네이티브는 공급자당 슬롯이 하나다). 같은 키면 한 번만 복사한다.
- Google 로그인(`oauth`) 연결은 가져오지 않는다. 토큰은 파싱 단계에서 건너뛰어 메모리에 복사하지 않는다.
- 버전 1이 아닌 형식, 알 수 없는 필드·공급자, 평문 파일, 다른 범위로 보호한 DPAPI 바이트, 1,000,000바이트 초과는 거절하고 양쪽 파일을 그대로 둔다. 평문 대체 경로는 없다.
- 승인은 미리 보기에 묶인다. 가져올 때 이전 파일을 다시 읽어 보호 바이트의 SHA-256과 연결별 결과가 미리 보기와 같을 때만 쓴다.

### 바꾼 파일

| 파일 | 내용 |
| --- | --- |
| `apps/editor-native/src/model_runtime/legacy_connections.rs` (새 파일) | 이전 연결 파일 읽기·분류·미리 보기·승인 가져오기 |
| `apps/editor-native/src/model_runtime/legacy_connections_tests.rs` (새 파일) | 라이브러리 단위 테스트 7건 |
| `apps/editor-native/src/window_legacy_model_keys.rs` (새 파일) | 창의 미리 보기·승인 흐름과 테스트 |
| `apps/editor-native/src/model_credentials.rs` | `CredentialStore::set_if_absent` 추가(기존 함수는 그대로) |
| `apps/editor-native/src/model_runtime/mod.rs` | `pub mod legacy_connections;` 한 줄 |
| `apps/editor-native/src/profile_directory.rs` | `ProfileDirectory::legacy_connections_file` 추가 |
| `apps/editor-native/src/document_menu.rs` | `MenuCommand::ImportLegacyModelKeys = 1971`, AI 메뉴 항목, ID 표 한 줄씩 |
| `apps/editor-native/src/window.rs` | 명령 분기 한 줄, `mod window_legacy_model_keys` 선언 |
| `apps/editor-native/src/bin/jueony-workspace.rs` | 읽기 전용 `preview-model-keys` 하위 명령 |
| `scripts/Test-NativeLegacyModelKeyPreview.ps1` (새 파일) | 합성 대조와 실사용 프로필 opt-in 읽기 전용 확인 |
| `apps/editor-native/.dosa/model_runtime/legacy_connections.md` (새 파일), `.dosa/model_credentials.md`, `.dosa/profile_directory.md` | 계약 |

### 작성한 테스트(합본 빌드 표적)

라이브러리(`cargo test --lib legacy_connections`):

- `legacy_keys_are_previewed_then_copied_into_empty_native_slots_and_the_source_is_preserved`
- `an_existing_native_key_is_never_replaced_by_a_legacy_key`
- `custom_addresses_sign_in_tokens_and_local_connections_are_not_copied`
- `different_keys_for_one_provider_are_refused_and_identical_keys_are_copied_once`
- `newer_versions_plaintext_and_damaged_sources_are_rejected_without_any_write`
- `a_source_or_slot_that_changes_after_the_preview_stops_the_import`
- `official_addresses_are_matched_by_exact_host_only`

앱 바이너리, 창 없이 실행:

- `r14_profile_review_creates_no_key_folder_until_the_import_is_approved`
- `r14_preview_and_result_text_name_outcomes_without_key_text`

앱 바이너리, `native-isolated-desktop-tests` 기능의 격리 Win32:

- `r14_legacy_model_keys_menu_previews_cancels_and_imports_without_replacing`

스크립트: `pwsh scripts/Test-NativeLegacyModelKeyPreview.ps1 -Executable <jueony-workspace.exe>`는 합성 파일로 결과 세 가지와 새 버전·평문 거절, 키 문자열 미출력을 확인한다.

모든 테스트는 합성 키와 임시 폴더만 쓴다. 실제 프로필의 `connections.dpapi`와 실제 키는 읽지 않았다.

### 못 끝낸 것과 이유

- **실사용 프로필 검수 — 외부 환경 필요.** 실제 이전 설치가 남긴 `connections.dpapi`로 가져오기를 확인하려면 그 파일을 만든 Windows 계정에서 실행해야 한다. 절차는 `pwsh scripts/Test-NativeLegacyModelKeyPreview.ps1 -Executable <exe> -ConnectionFile "$env:LOCALAPPDATA\Jueony\connections.dpapi" -AcknowledgeRealProfile`로 읽기 전용 결과를 본 뒤 편집기 메뉴에서 승인하는 것이다. 스크립트는 키와 (기본값으로는) 연결 이름을 출력하지 않는다.
- **구형 열린 탭 세션 이관 — 미착수.** 네이티브 `DocumentTabSession`은 창의 메모리 상태이고 디스크에 저장하는 탭 목록이 없어 옮겨 놓을 대상이 없다. 구형 쪽에도 `activeDocumentId`·`documentOrder`와 문서 레코드를 내보내는 기능이 없고, 기존 가져오기는 이 필드를 거절하도록 이미 검증되어 있다(`tests/native_workspace_import.rs`). 탭 세션 저장 형식(업무·문서 소유, 순서, 활성 탭, 경로·내용 지문)을 먼저 정해야 하며 다른 세션의 탭·셸 작업과 겹치므로 여기서 스키마를 새로 만들지 않았다.
- **구형 IndexedDB에서 직접 읽기 — 미착수.** 이전 편집기의 업무·채팅·설정은 Chrome/Edge 프로필의 IndexedDB·localStorage에 있어 네이티브가 직접 읽지 않는다. 기존 `jueony-webview-workspace-export` v1 파일 가져오기 경로는 바꾸지 않았다.
- **Google 로그인 토큰 승계 — 하지 않음(설계상).** 이전 앱 등록에 묶인 갱신 토큰이며 네이티브 릴리스 빌드에는 Google 데스크톱 로그인 슬롯이 없다.

## 2차

통합 담당의 2차 요청(1차 노트의 남은 항목 중 코드로 할 수 있는 것)에 대한 기록이다. 항목마다 시작 전에 `claude/native-integration-20261201`을 합쳤다. 빌드·테스트는 여전히 실행하지 않았다.

### G099 2차

#### 구현한 사용자 동작

- **같은 쪽 각주·머리말 여러 개의 기록 분리.** 본문 각주(한 문단·2–8문단)와 미주, 두 문단·여러 문단 머리말·꼬리말의 선택 기록을 소유자별 파일(`…footnote.s<구역>-p<문단>-c<컨트롤>.json`, `…header-two-paragraphs.s…-c…-<all|even|odd>.json` 등)에 둔다. 같은 쪽 두 각주나 홀수·짝수 머리말을 번갈아 열어도 서로의 선택을 덮어쓰지 않는다. 소유자 기록이 아직 없으면 1차까지의 단일 슬롯 기록을 그 소유자의 것일 때만 읽고, 저장은 소유자 파일에 한다(단일 슬롯 파일은 바꾸지 않음).
- **5–8문단 머리말·꼬리말.** 엔진에 읽기 전용 투영 `header_footer_view`(2–8문단)를 추가했다. 편집 양식(`header_footer_form`)은 그대로 네 문단 한도다. 편집기의 머리말·꼬리말 편집 명령이 3–8문단 이야기를 읽기 전용 보기("여러 문단 보기")로 열고 선택을 복원한다. 3–8문단 기록은 문단별 서식 지문을 하나의 다이제스트와 문단 수로 줄여 2 KB 기록 한도 안에 둔다(1차에서 만든 미배포 형식을 바꿈).
- **여러 쪽 문서의 다문단 각주.** 엔진의 3·4·5–8문단(및 두 문단 단독) 각주 보기가 한 쪽 문서·첫 쪽·번호 `1)`에만 묶여 있던 것을 "그 쪽에 렌더된 유일한 본문 각주"와 "각주 자신의 번호"로 바꿨다. 편집 경로(`direct_footnote_on_page`, 각주 스타일 정렬)는 한 쪽 규칙을 유지한다. 각주가 다음 쪽으로 이어져 그 쪽에서 전부 보이지 않으면 기존 렌더 대조가 거절한다. 같은 쪽 두 각주(쌍) 보기는 여전히 한 쪽 문서 첫 쪽만 받는다.

#### 바꾼 파일

- `apps/editor-native/src/footnote_view.rs`: 소유자별 `load/save_body_note_view_for`, `load/save_paragraph_footnote_for`, `owner_extension`
- `apps/editor-native/src/header_footer_view_state.rs`: `load/save_two_paragraph_story_for`, 소유자별 3–8문단 기록, `STORY_VIEW_PARAGRAPHS = 3..=8`
- `apps/editor-native/src/window_document_view.rs`: 네 흐름을 소유자별 기록으로 전환, 5–8문단 제목
- `apps/editor-native/src/{adapters/rhwp_wrap.rs, host.rs, jueony.rs, preview.rs}`: `header_footer_view` 경로
- `engine/rhwp-wrap/src/rhwp/header_footer_form.rs`: `story_paragraphs_within`, `header_footer_view`(편집 양식은 불변)
- `engine/rhwp-wrap/src/lib.rs`: `Document::header_footer_view`
- `engine/rhwp-wrap/src/rhwp/notes.rs`: `sole_footnote_on_page`, `root_footnote_number`, 읽기 전용 보기 세 곳, `footnote_page_size`의 첫 쪽 조건 제거
- `engine/rhwp-wrap/src/rhwp/two_paragraph_footnote_view_test.rs`, `engine/rhwp-wrap/src/rhwp/story_evidence.rs`: 시험

#### 작성·변경한 테스트(합본 빌드 표적)

- 앱: `g099_footnotes_of_different_owners_keep_separate_records_and_read_the_earlier_slot`, `g099_paragraph_footnote_records_are_kept_per_owner`, `g099_two_paragraph_story_records_are_kept_per_declaration_and_read_the_earlier_slot`, `g099_three_and_four_paragraph_story_selection_is_bound_to_owner_page_text_and_formats`(8문단·9문단·기록 크기 추가)
- 엔진: `g099_five_paragraph_header_is_viewable_while_the_editable_form_keeps_four`, `g099_multi_paragraph_root_footnote_on_a_later_page_in_both_formats`
- **변경한 기존 단언:** `exercise_four_paragraph_note`(`g099_four_paragraph_root_footnote_hwp/hwpx`)의 두 쪽 문서 대조가 "첫 쪽도 거절"에서 "첫 쪽은 네 문단 원문, 둘째 쪽은 거절"로 바뀌었다. 이번 요청이 없앤 제한을 그대로 단언하던 부분이다.

#### 남은 것

- 5문단 머리말 엔진 시험은 머리말 여백을 14,000 HWPUNIT로 넓혀 다섯 줄이 머리말 영역 안에 그려지게 했다. 기본 여백에서는 영역 밖 글줄을 기존 규칙대로 거절하므로 보기가 열리지 않는다(실행으로 확인 필요).
- 같은 쪽 두 각주(쌍)의 여러 쪽 문서, 9문단 이상 이야기, 표 셀 안 각주는 미착수다.
- 3–8문단 머리말과 둘째 쪽 각주의 Win32 재시작 표적은 시료 생성기가 없어 쓰지 않았다.

### R14 2차

#### 판단: 이전 편집기 IndexedDB 직접 읽기

직접 읽기는 구현하지 않았다. 이전 편집기의 업무·채팅·열린 문서는 Chrome/Edge 프로필의 IndexedDB(`jueony-workspaces`, 저장소 `state`·`documents`)에 있다. 네이티브가 이를 읽으려면 브라우저별 LevelDB 파일, 압축, V8 구조화 직렬화를 모두 해석해야 하고, 브라우저가 실행 중이면 잠긴 파일을 읽게 된다. 근거는 다음과 같다.

- 열린 문서 레코드의 `fileConnection`은 브라우저 `FileSystemFileHandle`의 구조화 복제본과 지문뿐이다. 파일 경로가 없고 브라우저 밖에서는 핸들을 되살릴 수 없다. 데스크톱 호스트의 핸들은 IndexedDB에 저장되지 않는다는 주석도 있다(`dad61690f^:apps/editor/src/adapters/files/file-connection.ts`).
- 따라서 직접 읽어도 얻는 것은 문서 바이트와 탭 순서다. 이것은 명시적 내보내기 파일로 같은 형태를 전달할 수 있다.

그래서 기존 내보내기 경로를 버전 2로 넓혔다. 버전 2를 만드는 이전 편집기 쪽 내보내기는 이 저장소에 없다. 이전 설치에서 내보내기 파일을 만드는 일은 외부 환경이 필요하다.

#### 구현한 사용자 동작

- **네이티브 탭 기록과 다시 열기(새 동작).** 탭을 열고, 바꾸고, 닫을 때 현재 업무에 속한 저장된 문서의 탭 순서와 활성 문서를 업무별 파일에 기록한다. **업무 → 이전에 열었던 문서 다시 열기**로 아직 열지 않은 문서를 순서대로 열고, 기록된 활성 문서로 돌아간다. 없는 파일은 건너뛰고 그 수를 알린다. 시작할 때 자동으로 열지는 않는다(실행 인수와 복구 확인 흐름과 겹치지 않게 하기 위해서다).
- **이전 편집기의 `activeDocumentId`·`documentOrder` 이관.** 내보내기 버전 2에서는 업무에 `activeDocumentId`와 `documentOrder`를, 최상위에 `documents`(id, workspaceId, name, format `hwp|hwpx`, base64 bytes, 소문자 SHA-256, dirty)를 둘 수 있다. 업무 가져오기의 미리 보기에 문서 수가 나온다. 승인하면 업무·채팅을 가져온 뒤 각 문서를 그 업무의 저장하지 않은 복구 문서로 만든다. 순서는 기록 시각으로 지키고, 활성 문서를 가장 최근으로 둔다. 문서 수가 64개를 넘거나 SHA-256·형식 서명·base64가 맞지 않거나, 순서나 활성 문서가 그 업무 소유가 아니거나, 알 수 없는 필드가 있으면 아무것도 가져오지 않는다. 버전 1은 기존처럼 이 필드를 거절한다.

#### 바꾼 파일

- `apps/editor-native/src/workspaces/open_tabs.rs`(새 파일), `workspaces/mod.rs`: `OpenTabStore`, `OpenTabList`
- `apps/editor-native/src/workspaces/legacy_import.rs`: 버전 2 파싱, `append_with_documents`, base64·서명 검사. v1 경로의 동작은 바꾸지 않았다.
- `apps/editor-native/src/workspaces/store.rs`: `import_previewed_legacy_with_documents`, `preview_legacy_documents`
- `apps/editor-native/src/legacy_documents.rs`(새 파일), `main.rs`: 문서를 복구 문서로 만든다.
- `apps/editor-native/src/profile_directory.rs`: `for_recovery_workspace`
- `apps/editor-native/src/workspace_dialog.rs`: 미리 보기 문구, 가져오기 경로를 새 메서드로 바꿈, 복구 문서 게시
- `apps/editor-native/src/window_open_tabs.rs`(새 파일), `window.rs`(모듈 한 줄), `window_tabs.rs`(`refresh_active_tab` 끝에 한 줄), `document_tab_session.rs`(`parked_document`), `window_document_view.rs`(`tab_entry`), `document_menu.rs`(`ReopenPreviousTabs = 1972`), `window_menu_dispatch.rs`(분기 한 줄)
- `apps/editor-native/.dosa/workspaces/open_tabs.md`(새 파일)

#### 작성·변경한 테스트(합본 빌드 표적)

- 라이브러리: `r14_open_tabs_round_trip_per_workspace_and_keep_exact_paths`, `r14_invalid_lists_and_newer_or_damaged_records_are_refused_without_rewrite`
- 앱 바이너리: `r14_capture_times_keep_tab_order_and_make_the_active_document_newest`, `r14_legacy_documents_become_drafts_of_their_imported_workspace_only`
- 통합(`--test native_legacy_documents_import`): `r14_base64_fixture_encoder_matches_known_values`, `r14_version_two_export_imports_open_documents_in_tab_order_with_the_active_one`, `r14_version_two_documents_are_checked_before_anything_is_imported`
- **변경한 기존 단언:** `tests/native_workspace_import.rs`의 "미래 내보내기 버전" 대조를 `exportVersion 2`에서 `3`으로 옮겼다. 버전 2가 이번에 정의되었기 때문이다. 같은 시험의 "v1에 탭 필드가 있으면 거절" 단언은 그대로 통과해야 한다.

#### 남은 것

- 탭 기록과 다시 열기의 Win32 시험은 쓰지 않았다(합본에서 기존 탭 시험 패턴으로 추가해야 한다).
- 이전 편집기에서 버전 2 파일을 만드는 내보내기: 외부 환경 필요.
- 복구 관리자가 기록 시각 순서로 보여 주는지는 확인하지 않았다.

### N017 2차

#### 대상 판단

목록 밖 화면 상태 가운데 네이티브에 화면이 이미 있는 것만 다뤘다.

| 상태 | 네이티브 화면 | 처리 |
| --- | --- | --- |
| 편집 창 위치·크기·최대화(창 위치·DPI) | 있음. 시작 맞춤만 있고 저장은 없었다. | 이번에 저장·복원 |
| 왼쪽 업무 패널 표시 | 있음(`업무 → 업무 패널`). 저장은 없었다. | 이번에 저장·복원 |
| 문서 옆 채팅 기록·집중 보기·채팅 너비 | 있음 | 이미 저장됨(`chat-pane-view-v1.txt`, `chat-pane-width-v1.txt`) |
| 리본, 스타일 작업 창, 문단 부호·조판 부호, 격자·눈금자, 테마 | 없음(`hangul_command_map.rs`에 미구현 또는 부분으로 표시) | 화면이 생긴 뒤 다룰 일이다 |
| 상황선 | 페이지 아래 상태 표시만 있고 켜고 끄는 기능이 없다 | 저장할 상태가 없다 |

#### 구현한 사용자 동작

- 편집 창을 닫으면 보통 위치·크기와 최대화 여부를 프로필에 기록하고, 다음 시작 때 숨긴 창에 적용한 뒤 보통 크기 또는 최대화로 표시한다. 기록된 틀이 어느 모니터에도 걸치지 않으면(모니터를 뺀 경우 등) 무시하고 기존 시작 맞춤을 쓴다. 크기 200×160 미만, 32,767 초과, DPI 48–960 밖의 값은 저장하지도 읽지도 않는다.
- 업무 패널을 열거나 닫으면 그 상태를 기록하고, 다음 시작 때 열린 상태였으면 다시 연다.
- 두 값 모두 환경 목록(`environment_defaults.rs`)과 측정 시트에 "미측정" 항목으로 추가했다.

#### 바꾼 파일

- `apps/editor-native/src/screen_state.rs`(새 파일), `lib.rs`: `ScreenStateStore`, `WindowPlacementState`
- `apps/editor-native/src/window_screen_state.rs`(새 파일)
- `apps/editor-native/src/window.rs`: 모듈 한 줄, 시작 때 창 위치 적용(두 줄 추가, `ShowWindow` 인수 한 줄 변경), 업무 패널 복원 한 줄, `WM_DESTROY`에 기록 한 줄
- `apps/editor-native/src/window_chat_pane.rs`: `toggle_workspace_pane` 끝에 저장 한 줄, `workspace_pane_shown`
- `apps/editor-native/src/environment_defaults.rs`, `.dosa/environment_defaults.md`

#### 작성한 테스트(합본 빌드 표적)

- `n017_window_placement_and_workspace_pane_survive_a_new_store_and_default_when_absent`
- `n017_invalid_frames_and_newer_or_damaged_files_are_refused_without_rewrite`
- 기존 `n017_settings_are_unique_and_name_a_measurement_transition`가 새 항목 두 개도 검사한다.

#### 남은 것

- 실제 창 닫기와 재시작에서 위치·최대화·업무 패널이 돌아오는지 보는 Win32 시험은 쓰지 않았다. 창을 닫을 때 기록하므로 프로세스를 다시 띄우는 시험이 필요하다.
- 다른 DPI 모니터로 옮겨진 창의 복원은 Windows의 `WM_DPICHANGED` 처리에 맡겼고, 물리 다중 모니터 확인은 외부 환경이 필요하다.
- 한글 2024의 같은 상태 수명은 미측정이다(측정 시트에 추가).

## 3차

통합 담당의 3차 요청(G099 미착수 항목과 머리말·꼬리말 편집 양식 한도)에 대한 기록이다. 시작과 항목마다 `claude/native-integration-20261201`을 합쳤다. 빌드·테스트는 실행하지 않았다.

### 구현한 것

- **여러 쪽 문서의 같은 쪽 두 각주(쌍).** 두 문단 각주 두 개가 함께 그려진 쪽이면 문서의 어느 쪽에서도 소유자별로 읽는다. 표시 번호는 각 각주에 저장된 번호를 쓰고, 본문 표시와 각주 영역에 그려진 번호가 그와 같아야 한다(`b4975dfe3`).
- **9–16문단 이야기.** 머리말·꼬리말 읽기 전용 보기와 본문 각주 보기를 글상자 이야기와 같은 16문단까지 넓혔다(엔진 `header_footer_view`, 확장 각주 5–16문단, 이야기 증거 16문단, 앱 기록 3–16문단; `8b538af35`). 기록은 서식 지문을 다이제스트 하나로 줄이므로 16문단도 1 KB 미만이다.
- **머리말·꼬리말 편집 양식 1–8문단.** 편집 양식(`header_footer_form`)의 한도를 4에서 8로 늘렸다. 대상 문단 하나를 바꾸고 나머지 문단의 원문·서식이 그대로인지 보는 기존 검사는 문단 수와 관계없이 그대로다(`5f240e2a5`).
- **표 셀 안 각주 — 엔진 부분.** 준비된 원본은 표 셀 각주를 `FootnoteSource::TableCell`로 쪽 나누기에 넣지만, 공개 조회(`get_page_footnote_info_native`)는 셀 위치를 버린다. 엔진 패치 `zzz…(222개)-g099-cell-footnote.patch`가 `DocumentCore::page_cell_footnote_source_native`를 추가한다. 이 함수는 구역·본문 문단·표 컨트롤·셀 번호·셀 문단·셀 컨트롤·그려진 번호와 각주 전체가 그 쪽에 있는지를 돌려준다. 래퍼 `Document::page_cell_footnote_view(page)`는 그 쪽의 유일한 각주가 직접·병합 안 된·보호 안 된 표 셀 문단의 각주이고 전체가 그려졌을 때만, 1–16문단 원문과 셀 주소·번호·문단별 서식 지문을 읽는다. 렌더 대조는 본문 각주와 같다(`f23c92a64`).
  - 패치 이름: 요청한 "z 320개"는 파일 이름이 351자가 되어 NTFS 한도(255자)를 넘는다. 그래서 기존 최장 접두 221개보다 하나 많은 222개를 썼다(247자, 정렬상 마지막).
  - 패치는 준비된 원본(`integration/build/rhwp-wrap/pinned-rhwp`) 사본에서 만들었고 `git apply --check --whitespace=error-all`로 적용을 확인했다. 줄 끝 공백은 빈 문맥 줄(공백 하나)뿐이며 기존 패치와 같은 형식이다.

### 시험 실패 수정(통합 담당 보고, `f17014f43`)

- `g099_four_paragraph_root_footnote_hwp/hwpx`(two_paragraph_footnote_view_test.rs:444): 2차에서 각주 번호를 원본 검사보다 먼저 읽게 바꾼 탓에, 없는 각주·본문이 `NoteNotFound`·`BodyNotFound` 대신 `UnsupportedContent`가 되었다. 원본 검사가 기대 번호를 선택값으로 받아 기존 순서대로 각주를 찾은 뒤 저장 번호를 돌려주게 고쳤다(`371223c16`).
- `g099_five_paragraph_header_is_viewable_and_editable_through_the_form`(story_evidence.rs:154): 시험이 다섯째 문단 끝에 빈 범위(`end..end`)로 삽입했다. 양식 편집은 바꿀 범위의 서식을 새 글자에 물려주므로 비어 있지 않은 범위만 받는다. 다섯 문단 양식과 머리말 영역은 문제가 아니었다(같은 시험의 앞 단언 통과). 시험이 마지막 글자 "째"를 "째 끝"으로 바꾸도록 고쳤다(`753ea8ac8`).

### 작성·변경한 테스트(합본 빌드 표적)

- 엔진: `g099_paired_root_footnotes_on_a_later_page_in_both_formats`, `g099_root_footnotes_up_to_sixteen_paragraphs_in_both_formats`, `g099_five_paragraph_header_is_viewable_and_editable_through_the_form`(이름·단언 변경), 통합 `--test cell_footnote_view`의 `g099_two_paragraph_footnote_in_a_direct_cell_is_read_with_its_cell_in_both_formats`, `g099_cell_footnotes_beside_another_note_in_protected_cells_or_in_the_body_are_refused`
- 앱: `g099_three_and_four_paragraph_story_selection_is_bound_to_owner_page_text_and_formats`(16·17문단 단언으로 변경)

### 남은 것

- **표 셀 안 각주의 앱 연결(메뉴·읽기 전용 보기·소유자별 선택 기록·재시작 복원) — 진행 중.** 엔진 조회까지 커밋했다.
- 같은 쪽에 각주가 셋 이상이거나, 쌍 중 하나라도 세 문단 이상인 경우는 미착수다.
- 다음 쪽으로 이어지는 각주(조각만 그려진 쪽)는 읽지 않는다.

## 4차

통합 담당의 4차 요청(3차 노트에 남긴 코드 항목)에 대한 기록이다. 시작 전에 `claude/native-integration-20261201`을 합쳤고(`6db17e4fb`까지 빨리 감기), 끝에 한 번 더 합쳤다(`aea18887d`까지 빨리 감기, 충돌 없음). 빌드·테스트는 실행하지 않았다.

### 구현한 것

- **표 셀 각주의 앱 연결(`6d9cb3d8a`).** 엔진 패치 `g099-cell-footnote`는 3차에 커밋한 그대로 쓴다.
  - 읽기 경로: 엔진 `Document::page_cell_footnote_view`를 R04 계약에 맞춰 이었다. 순서는 `DocumentReads::page_cell_footnote_view` → `RhwpWrap` 어댑터 → `Host` → `Jueony::page_cell_footnote_view`다. 앱 값 `note_editing::CellFootnoteView`에는 셀 문단 주소, 각주 컨트롤, 그려진 번호, 원문, 문단별 서식 지문이 담긴다.
  - 메뉴: "표 셀 미주 읽기" 다음에 "표 셀 각주 보기"를 넣었다(`MenuCommand::ViewCellFootnote = 1973`, 이 세션의 1970–1979 대역). 지금 쪽에 표 셀 각주 하나만 온전히 그려졌을 때 열린다. 아니면 상태 표시줄에 안내한다. 파일 대화상자 중이거나 입력기 조합 중이면 열지 않는다.
  - 보기: 한 문단 각주는 기존 읽기 전용 확인 창, 2–16문단은 문단 선택 창으로 연다(`story_dialog::view_cell_footnote`). 확인한 방향 있는 선택 범위를 기억한다.
  - 기록과 재시작 복원: `footnote_view::CellFootnoteSelection`. 기록은 다음 값에 묶인다.
    - 셀 소유자(구역·본문 문단·표 컨트롤·행·열·셀 문단·각주 컨트롤)
    - 쪽과 그려진 번호
    - 원문 지문과 문단 수, 문단 서식 지문의 다이제스트
    - 파일 지문과 세대
  - 셀 소유자마다 `…cell-footnote.s{구역}-p{문단}-t{표}-r{행}-c{열}-q{셀 문단}-n{컨트롤}.json`에 따로 저장한다(2 KB 한도). 다시 열 때 위 값이 하나라도 다르면 처음 위치에서 연다. 저장 직전에 탭·미리보기 소유자·투영·원본 범위가 그대로인지 다시 본다. 머리말 보기 흐름과 같은 방식이다.
- **같은 쪽 각주 셋 이상과 긴 짝(`b5eab8fd5`).** 준비된 원본의 공개 조회(`get_page_footnote_info_native`, `build_page_render_tree`)만으로 래퍼에서 처리했으므로 엔진 패치는 만들지 않았다. 225개 접두 패치도 없다.
  - 래퍼 `notes.rs`의 쌍 전용 경로를 `grouped_root_footnote_view`로 바꿨다. 다음을 모두 만족하면 선택한 각주를 읽는다.
    - 그 쪽의 본문 각주는 2–16개이고, 모두 1–16문단의 평문 각주다.
    - 각주마다 번호와 본문 표시 위치가 다르다.
    - 모든 각주가 각주 영역에 쪽 순서대로 온전히 그려졌다.
    - 선택한 각주의 문단 수가 보기 종류(2, 3, 4, 5–16)와 맞는다.
  - 두 문단, 세 문단, 네 문단, 5–16문단 보기가 모두 혼자가 아닌 쪽에서 이 경로를 쓴다. 그래서 앱은 기존 2→3→4→확장 순서를 그대로 따라 같은 쪽의 여러 각주를 연다. 선택 기록은 2차의 소유자별 기록을 그대로 쓴다. 이야기 증거는 쪽과 무관하다.
  - 쪽 그림 대조 함수 `root_body_note_markers_match_numbers`, `footnote_paint_matches_model_list`는 고정 길이 배열 대신 슬라이스를 받게 넓혔다. 쓰이지 않게 된 `root_footnote_number`는 지웠다.
  - 셀 각주와 본문 각주가 한 쪽에 섞이면 여전히 읽지 않는다. `page_root_footnote_owner`가 본문 출처만 받기 때문이다.

### 작성·변경한 테스트(합본 빌드 표적)

- 앱(footnote_view.rs):
  - `g099_cell_footnote_selection_restores_only_the_same_cell_owner_number_text_and_formats`
  - `g099_cell_footnote_records_are_kept_per_cell_owner_and_scope`
- 엔진(two_paragraph_footnote_view_test.rs):
  - `g099_three_root_footnotes_on_one_page_in_both_formats`(2·2·1문단 각주 셋)
  - `g099_root_footnote_pairs_with_a_longer_note_in_both_formats`(2+3문단, 5+4문단)
- 바꾼 단언: `exercise_paired_note`(`g099_two_root_two_paragraph_footnotes_hwp/hwpx`)의 끝부분.
  - 이전에는 빈 셋째 각주가 있는 쪽을 거부한다고 단언했다. 이제 셋째 각주는 허용 대상이다.
  - 그래서 셋째 각주를 첫째와 같은 본문 위치에 넣어 쪽이 모호해질 때 거부하는지 보는 단언으로 바꿨다.
  - 빈 각주(앞 공백만 있는 각주)가 그림 대조를 통과하는지는 시험을 돌리지 않아 확신할 수 없어 단언에서 뺐다.

### 남은 것

- 표 셀 각주의 Win32 메뉴 시험(창 → 메뉴 → 대화상자 → 재시작 복원)은 쓰지 않았다. 셀 각주가 든 앱 시험용 원본이 없고, 앱 크레이트는 `rhwp` 모델을 직접 만들 수 없다. 엔진 시험 `cell_footnote_view.rs`의 원본을 내보내는 환경 변수 경로를 붙이면 고정 원본을 만들 수 있다.
- 표 셀 각주는 그 쪽의 유일한 각주일 때만 읽는다. 한 쪽에 셀 각주가 여럿이거나 셀 각주와 본문 각주가 섞이면 읽지 않는다.
- 한 쪽에 각주가 17개 이상이거나 다음 쪽으로 이어지는 각주(조각)가 있으면 읽지 않는다.
- `hangul_command_map.rs`의 "각주" 행에는 새 명령을 넣지 않았다. 공유 표이고, 그 행의 활성 조건(본문 캐럿)이 쪽 단위 보기와 맞지 않는다.

## 5차

통합 담당의 5차 요청에 대한 기록이다. 시작 전에 `claude/native-integration-20261201`을 합쳤다(`92963ad0e`까지). 빌드·테스트는 실행하지 않았다.

### 표 셀 각주의 앱 연결 위치(4차 `6d9cb3d8a`에서 이미 끝남)

4차에서 엔진 읽기(`f23c92a64`) 위에 앱 쪽 연결까지 마쳤고, 통합 브랜치에 들어가 있다. 연결 위치는 다음과 같다(5차에서 바뀐 이름 반영).

- 계약과 어댑터: `contracts_queries.rs`의 `DocumentReads::page_cell_footnote_views` → `adapters/engine_queries.rs` → `adapters/rhwp_wrap.rs`의 `RhwpWrap::page_cell_footnote_views` → `host.rs` → `jueony.rs`의 `Jueony::page_cell_footnote_views`. 앱 값은 `note_editing::CellFootnoteView`다.
- 미리보기: `preview.rs`의 `Preview::cell_footnote_view`가 지금 쪽의 셀 각주 하나를 고른다(아래 선택 규칙).
- 메뉴: `document_menu.rs`의 `MenuCommand::ViewCellFootnote = 1973`("표 셀 각주 보기", "표 셀 미주 읽기" 다음). `window_menu_dispatch.rs`에서 `view_cell_footnote`로 보낸다.
- 보기 흐름: `window_document_view.rs`의 `WindowState::view_cell_footnote`. 대화상자는 `story_dialog.rs`의 `view_cell_footnote`(한 문단은 확인 창, 2–16문단은 문단 선택 창)다.
- 기록·재시작 복원: `footnote_view.rs`의 `CellFootnoteSelection`과 `ViewPreferencesStore::load_cell_footnote`/`save_cell_footnote`. 셀 소유자마다 `…cell-footnote.s…-p…-t…-r…-c…-q…-n….json`에 저장한다.

### 구현한 것

- **같은 쪽의 다른 각주와 함께 있는 표 셀 각주(`dfb2616a8`).** 엔진 패치는 새로 만들지 않았다. 3차 패치의 `page_cell_footnote_source_native(page, footnote_index)`가 이미 쪽의 아무 각주 칸이나 받기 때문이다.
  - 래퍼 `notes.rs`에서 4차의 본문 각주 묶음 검사와 셀 각주 검사를 `page_footnotes` 하나로 합쳤다. 한 쪽의 각주 1–16개가 본문 각주이거나 직접 표 셀 각주이고, 저마다 1–16문단의 평문이고, 번호·소유자·본문 표시 위치가 서로 다르고, 각주 영역에 쪽 순서대로 온전히 그려졌을 때만 읽는다.
  - 셀 각주의 본문 표시는 표 노드 안에 있어 본문 표시 대조가 들어가지 않는다. 그래서 셀 각주만 있는 쪽은 4차와 같이 각주 영역 대조만 한다.
  - 새 엔진 함수 `Document::page_cell_footnote_views(page)`가 그 쪽의 셀 각주를 쪽 순서대로 모두 돌려준다. 기존 `page_cell_footnote_view(page)`(그 쪽의 유일한 각주)는 그대로 두고 새 함수 위에 얹었다.
  - 본문 각주 보기(두·세·네·5–16문단)도 같은 쪽에 셀 각주가 있으면 이제 읽는다.
  - 앱 계약은 4차의 `page_cell_footnote_view`(유일한 각주)를 `page_cell_footnote_views`(목록)로 **바꿨다**. 이 세션이 4차에 추가한 메서드이고 구현체는 `RhwpWrap` 하나다.
- **선택 규칙(`41f0d7db0`).** `CellFootnoteView::choose`는 캐럿이 든 셀 문단의 각주를 먼저 고르고, 없으면 캐럿이 든 셀의 첫 각주, 그것도 없으면 그 쪽의 유일한 셀 각주를 고른다. 캐럿 없이 셀 각주가 여럿이면 열지 않고 안내한다. 각주만 든 셀 문단에는 캐럿이 들어가지 못할 수 있어 같은 셀의 다른 문단도 받도록 했다.
- **Win32 메뉴 시험(`6c1ca102e`).** `window_cell_footnote_view_test.rs`(`window_footnote_test`의 하위 모듈, 선언 한 줄)를 추가했다. 엔진 시험이 `JUEONY_G099_CELL_FOOTNOTE_FIXTURES` 폴더에 `cell-two-paragraph-note.{hwp,hwpx}`와 `cell-pair-notes.{hwp,hwpx}`를 내보내면, 앱 시험이 다음을 확인한다.
  - 메뉴로 연 대화상자에서 고른 방향 있는 범위가 저장되고, 취소는 기록을 바꾸지 않는다.
  - 프로세스를 다시 띄운 뒤 같은 범위가 복원되고, 같은 바이트의 다른 파일은 기록을 물려받지 않는다.
  - 셀 각주 둘이 있는 쪽에서 캐럿이 셀에 없으면 대화상자를 열지 않는다.
  - 원본 파일은 바뀌지 않는다.

### 작성·변경한 테스트(합본 빌드 표적)

- 엔진(`tests/cell_footnote_view.rs`): `g099_cell_footnotes_sharing_a_page_are_read_by_owner_in_both_formats`(셀 둘, 본문 각주 + 셀 각주). 기존 두 시험에는 원본 내보내기와 셀별 번호(1, 2) 부여를 붙였다. 셀 둘 거부 단언은 유일한 각주 함수에 대해서는 그대로다.
- 앱(footnote_view.rs): `g099_cell_footnote_view_opens_the_caret_cell_note_or_the_only_one`
- 앱(Win32, `#[ignore]`): `g099_cell_footnote_view_restores_its_selection_after_restart_in_both_formats`와 자식 프로세스용 `g099_cell_footnote_restart_probe`. 실행 순서는 엔진 시험을 `JUEONY_G099_CELL_FOOTNOTE_FIXTURES`(빈 절대 경로 폴더)와 함께 먼저 돌리고, 같은 변수로 앱 시험을 `--ignored`로 돌리는 것이다.

### 남은 것

- 캐럿을 셀 각주가 있는 셀에 둔 상태의 Win32 시험은 쓰지 않았다. 각주만 든 셀 문단에 시험용으로 캐럿을 넣는 공개 훅이 `model-loopback-tests` 기능에만 있다. 선택 규칙 자체는 단위 시험으로 확인한다.
- 한 쪽에 각주가 17개 이상이거나, 다음 쪽으로 이어지는 각주(조각)나 글상자 안 각주가 있으면 읽지 않는다.
- `hangul_command_map.rs`의 "각주" 행에는 새 명령을 넣지 않았다(4차와 같은 이유).

## 6차

통합 담당의 6차 요청(5차 노트에 남긴 "셀 각주가 있는 셀에 캐럿을 둔 상태의 Win32 시험")에 대한 기록이다. 시작 전에 `claude/native-integration-20261201`을 합쳤다(`f6c65a8a4`까지). 빌드·테스트는 실행하지 않았다.

### 판단

- 엔진은 컨트롤이 든 셀 문단에 캐럿을 두지 않는다(`resolve_cell_paragraph`가 컨트롤 있는 문단을 `UnsupportedContent`로 거부). 그래서 각주만 든 셀 문단에는 사용자도 캐럿을 둘 수 없다. 실제로 캐럿이 놓이는 곳은 같은 셀의 다른 평문 문단이며, 5차 선택 규칙의 "같은 셀의 첫 각주" 단계가 이 경우를 받는다.
- 그래서 시험 원본에 각 셀을 [각주를 가진 빈 문단, 평문 문단 "셀 글"]로 만들고, 평문 문단에 캐럿을 둔다.
- 캐럿 훅은 새로 만들지 않고 기존 시험 전용 훅 `Preview::select_simple_cell_text_for_test`의 조건을 `#[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]`에서 `#[cfg(all(test, feature = "native-isolated-desktop-tests"))]`로 넓혔다. 이 훅은 클릭과 같은 검사(`set_cell_selection`)를 거치므로 제품이 받지 않는 위치에는 캐럿을 두지 않는다. 제품 코드에는 노출되지 않는다. 기존 호출자(모두 두 기능을 켠 시험)는 그대로 동작한다.

### 구현한 것(`6d1ca536e`)

- 엔진 시험(`tests/cell_footnote_view.rs`):
  - 도우미 `table_with_cell_notes_and_text`. 셀마다 준비된 원본의 `insert_text_in_cell_native`와 `split_paragraph_in_cell_native`(0 위치 분할)로 빈 문단과 평문 문단을 만든 뒤 빈 문단에 각주를 넣는다.
  - 시험 `g099_cell_footnotes_beside_plain_cell_paragraphs_in_both_formats`. 두 셀의 각주가 셀·번호(1, 2)대로 읽히고, 평문 문단은 읽히고, 각주 문단은 셀 문단으로 읽히지 않는지 본다. `JUEONY_G099_CELL_FOOTNOTE_FIXTURES`가 있으면 `cell-pair-notes-with-text.{hwp,hwpx}`를 내보낸다.
- Win32 시험(`window_cell_footnote_view_test.rs`, 5차 시험에 이어 붙임):
  - 캐럿이 셀에 없으면 아무것도 열지 않는다.
  - 오른쪽 셀 평문 문단에 캐럿을 두면 오른쪽 셀 각주(번호 2)를 연다. 범위를 저장한다.
  - 왼쪽 셀로 옮기면 왼쪽 셀 각주(번호 1)를 열고 기록이 따로이므로 처음 위치에서 연다.
  - 다시 오른쪽으로 오면 저장한 범위가 돌아온다.
  - 프로세스를 다시 띄운 뒤에도 오른쪽 범위가 복원되고 왼쪽은 처음 위치다. 원본 파일은 바뀌지 않는다.
  - 부모 시험은 자식 프로세스 출력에서 두 형식 모두의 "caret cell footnote selection restored per cell"을 확인한다.

### 실행 순서(통합 담당용)

1. 빈 절대 경로 폴더를 `JUEONY_G099_CELL_FOOTNOTE_FIXTURES`로 두고 엔진 `--test cell_footnote_view`를 돌려 원본 여섯 개(`cell-two-paragraph-note`, `cell-pair-notes`, `cell-pair-notes-with-text` × hwp/hwpx)를 만든다.
2. 같은 변수로 앱 `native-isolated-desktop-tests` 기능 시험 `g099_cell_footnote_view_restores_its_selection_after_restart_in_both_formats`를 `--ignored`로 돌린다.

### 남은 것

- 한 셀 문단에 각주가 둘 이상이면 그 셀의 첫 각주만 메뉴로 열린다(다음 각주로 넘기는 명령 없음).
- 한 쪽에 각주가 17개 이상이거나, 다음 쪽으로 이어지는 각주(조각)나 글상자 안 각주가 있으면 읽지 않는다.

## 7차(시험 실패 수정)

- 통합 `97759b045`에서 `g099_four_paragraph_root_footnote_hwp/hwpx`가 실패했다(two_paragraph_footnote_view_test.rs:591). 네 문단 각주와 빈 둘째 각주가 같은 쪽에 있는 경우를 시험은 거절로 기대했지만, 4·5차에서 넓힌 계약(한 쪽의 온전한 평문 각주 2–16개를 소유자별로 읽음)에 따라 네 문단 원문을 읽어 냈다.
- 넓힌 계약이 의도이므로 코드는 그대로 두고 시험 기대값을 네 문단 원문으로 바꿨다.
- 이 실행 결과로 4차 노트에서 확신하지 못한 점이 풀렸다. 빈 각주(앞 공백만 있는 각주)도 각주 영역 그림 대조를 통과한다.

## 8차(시험 실패 수정)

- 통합 `cb8644793`에서 `environment_defaults::tests::n017_new_document_defaults_live_in_the_profile_and_reading_them_creates_nothing`이 실패했다(environment_defaults.rs:277 `InvalidEntry`).
- 원인: 9fd22c0e7에서 시험이 임의의 글꼴 ID `[1..7]`을 저장했다. 저장은 빈 문서 틀로 글꼴을 검사하는데(`initialize_blank_fonts`), 각 언어 칸의 ID가 그 칸에 선언된 글꼴 번호여야 한다. 빈 틀에 선언된 글꼴이 그보다 적어 거절되었다. 이 검사는 시험을 쓸 때 이미 있었으니 시험의 잘못이다.
- 수정: 제품 코드는 그대로 두었다. 시험이 `new_document_font_choices()`에서 언어마다 틀과 다른 선언 글꼴을(없으면 틀의 글꼴을) 골라 저장한다.

## 9차(각주 한도)

통합 `29d344a0d`를 합친 뒤 구현했다. 빌드·테스트는 실행하지 않았다. 엔진 패치는 없다.

- **다음 표 셀 각주(`af54c011d`).** 메뉴 "표 셀 다음 각주 보기"(`MenuCommand::NextCellFootnote = 1974`)와 연속키 Ctrl+G,N을 더했다. Ctrl+G,N은 앱의 단축키 표에도 저장소의 한글 2024 감사표(Ctrl+G의 C·T·L·P·W)에도 없어 Jueony 전용으로 적었다.
  - 이 창이 마지막으로 연 셀 각주(창·탭·판·쪽에 묶인 `thread_local` 커서) 다음의 같은 셀 각주를 연다. 같은 셀의 다른 문단 각주도 쪽 순서로 지나며, 마지막 다음에는 그 셀의 첫 각주로 돌아간다. 커서가 없거나 맞지 않으면 보기 명령과 같이 고른다.
  - 시험: 단위 `g099_next_cell_footnote_steps_through_one_cell_and_wraps`. 엔진 `g099_two_footnotes_in_one_cell_paragraph_are_read_in_order_in_both_formats`(원본 `cell-two-notes-one-paragraph` 내보내기). Win32 재시작 시험에 한 셀 문단의 두 각주를 넘기고 되돌아오는 절을 더했다. 연속키 단위 시험과 단축키 표 행도 더했다.
- **다음 쪽으로 이어지는 각주와 글상자 각주(`aa9d7a44a`).**
  - 쪽 대조를 일반화했다. 각주마다 시작점을 받아 그려진 범위를 돌려준다. 첫 칸은 앞 쪽에 표시가 있는 본문 각주의 나머지일 수 있고, 마지막 칸은 다음 쪽으로 이어지는 본문 각주일 수 있다.
  - 이어지는 각주는 표시가 있는 쪽에서만 읽는다. 다음 쪽이 바로 그 각주의 나머지로 시작하고, 이 쪽이 멈춘 자리에서 시작해 끝까지 그릴 때만 읽는다. 세 쪽 이상 걸치는 각주, 셀·글상자 각주의 조각은 거절한다.
  - 글상자 각주: 공개 쪽 조회가 글상자(도형 컨트롤)만 알려 주고 안의 문단·컨트롤은 알려 주지 않는다. 그래서 각주가 하나뿐인 글상자만 읽는다(`Document::page_text_box_footnote_views`, `TextBoxFootnoteView`). 셀 각주와 같은 쪽 대조를 거친다. 앱 메뉴 연결은 하지 않았다.
  - 시험(두 형식): `g099_root_footnote_continued_on_the_next_page_in_both_formats`는 각주 크기를 여러 가지로 바꿔 정확히 두 쪽에 걸치는 경우를 찾고, 하나도 없으면 실패한다. `g099_text_box_footnote_is_read_with_its_text_box_in_both_formats`는 각주 둘인 글상자의 거절도 확인한다.
- 남은 것: 글상자 각주의 앱 보기·기록, 세 쪽 이상 이어지는 각주, 한 글상자의 각주 여럿(쪽 조회가 문단을 알려 주는 엔진 패치가 필요).

## 10차(글상자 각주 앱 연결)

통합 `ae83b3e6a`를 합친 뒤 구현했다(`b50fd6326`). 빌드·테스트는 실행하지 않았다.

- 읽기 경로: `DocumentReads::page_text_box_footnote_views` → 어댑터 → `Host` → `Jueony::page_text_box_footnote_views` → `Preview::text_box_footnote_view`. 미리보기는 클릭으로 고른(또는 캐럿이 든) 본문 글상자의 각주만 고른다. 앱 값은 `note_editing::TextBoxFootnoteView`다.
- 여는 길: 새 메뉴 "글상자 각주 보기"(`MenuCommand::ViewTextBoxFootnote = 1975`). 기존 각주 명령(`EditFootnote`)도 글상자가 골라져 있으면 그 글상자 각주를 먼저 연다. 메뉴 활성 조건에 이 경우를 더했다. 대화상자는 표 셀 각주와 같은 읽기 전용 창이다(`story_dialog::view_text_box_footnote`).
- 기록·재시작 복원: `TextBoxFootnoteSelection`. 글상자 소유자(구역·문단·도형 컨트롤·글상자 문단·각주 컨트롤)마다 `…text-box-footnote.s…-p…-o…-q…-n….json`에 저장한다. 쪽·번호·원문·문단 서식·파일이 같을 때만 복원한다.
- 이어지는 각주: 엔진의 각주 보기가 두 쪽 증명 뒤 전체 원문을 돌려주므로, 앱의 기존 각주 보기가 두 부분을 한 창에 보여 준다. 앱 쪽 변경은 없다.
- 시험(두 형식):
  - 단위 `g099_text_box_footnote_selection_is_kept_per_text_box_and_restored_only_for_the_same_note`
  - Win32 `#[ignore]` `g099_text_box_and_continued_footnotes_restore_after_restart_in_both_formats`(자식 `g099_footnote_page_restart_probe`). 글상자 각주를 메뉴와 각주 명령으로 열고 범위를 저장·재시작 복원하며, 이어지는 각주를 표시 위치에서 한 창으로 열어 다음 쪽 부분까지 걸친 범위를 저장·복원한다.
  - 원본은 엔진 시험이 `JUEONY_G099_FOOTNOTE_PAGE_FIXTURES`(빈 절대 경로 폴더)에 `text-box-footnote`·`continued-root-footnote`(hwp·hwpx)로 내보낸다. 이어지는 각주 원본은 정확히 두 쪽에 걸침이 증명된 경우에만 나온다.
  - 시험용 훅 `Preview::select_text_box_for_test`는 `#[cfg(all(test, feature = "native-isolated-desktop-tests"))]`이며, 클릭과 같은 선택 상태를 만든다.
- 남은 것: 각주가 둘 이상인 글상자(엔진 쪽 조회가 글상자 안 문단을 알려 주지 않음), 표 셀·글상자 각주의 쪽 넘김.

## 11차(R14·N014·N015·N017 부분 항목)

통합 `09f0e76b7`을 합친 뒤 구현했다. 빌드·테스트는 실행하지 않았다. 네 ID의 네이티브 인수 조건은 같다: 업무 분리·복구·손상 처리·상태 수명. 그중 외부 환경 없이 할 수 있는 빈칸을 채웠다. N014·N015의 선택 기능 자체(그룹·깊은 그룹 글상자 등)는 nr18-selection 세션이 맡고 있어 손대지 않았다.

### 이번에 더한 것

- **손상 보기 기록 복구(`f58ab4f0d`, R14·N014·N015 공통).**
  - 문서의 보기 기록은 업무와 정규 경로를 담은 다이제스트로 이름이 정해진다. 주 기록은 `document-view-<다이제스트>.json`, 소유자별 기록은 `…<다이제스트>.<기록>.json`이다.
  - 지금까지는 어느 판도 읽을 수 없는 기록(스키마 번호가 있는 JSON이 아님)이 남으면 그 소유자의 선택을 다시 저장할 수 없었다. 주 기록이 깨지면 그 문서의 보기 상태 전체가 꺼졌다.
  - 이제 문서를 열 때 `ViewPreferencesStore::set_aside_damaged_view_records`가 그런 기록을 `<이름>.damaged-<SHA-256 앞 8바이트>`로 옮긴다. 바이트는 그대로 남기고, 같은 손상은 사본 하나만 둔다. 이후 새 기록을 저장할 수 있다.
  - 다음은 건드리지 않는다: 스키마 번호가 있는 기록(지원하지 않는 새 판 포함, 계속 거절), 다른 업무·문서의 기록, 판단하기에 너무 큰 기록, 링크.
  - 시험: `r14_damaged_view_records_are_set_aside_with_their_bytes_and_the_owner_can_be_saved_again`, `r14_a_damaged_main_document_record_is_set_aside_and_a_newer_one_is_kept`. 실제 기록 형식(N014 `cell-text-box`·`deep-group-text-box`, N015 `rectangle-set`, 셀 각주)으로 다음을 확인한다.
    - 손상 거절 → 옮김 → 빈 기록 → 다시 저장 → 새 저장소에서 복원(수명)
    - 새 판 기록 유지
    - 다른 업무 기록 분리
- **N017 창 위치·최대화·업무 패널 재시작(`c099afb67`).** Win32 시험 `n017_window_frame_maximized_state_and_workspace_pane_return_in_a_new_process`. 창을 닫을 때 기록한 보통 틀·최대화·업무 패널이 새 프로세스의 시작 경로에서 돌아오고, 읽기만으로 기록이 바뀌지 않는지 본다.
- **R14 열린 탭 기록의 업무 분리·재시작(`b4935bd68`).** Win32 시험 `r14_open_tabs_are_recorded_per_workspace_and_reopen_in_a_new_process`. 탭이 바뀔 때 한 업무의 문서 목록이 기록되고, 새 프로세스에서 같은 활성 탭으로 다시 열린다. 다른 업무로 바꾸면 다시 열 기록이 없고 앞 업무의 기록·원본이 그대로다.
- **복구 관리자 순서.** 2차에 남긴 확인 항목은 기존 시험 `lists_newest_snapshot_before_lexically_earlier_id`(수정 시각 최신순)가 덮는다. 관리자는 저장소 순서를 그대로 쓴다. 코드 변경은 없다.

### ID별 현재 범위와 남은 것

- **R14:** 구형 업무·반복 치환·모델 키(DPAPI)·열린 문서 가져오기(1–2차와 기존 근거), 미래 판 거절, 평문 거절, 손상 보기 기록 복구, 열린 탭의 업무 분리·재시작. 남은 것(외부 환경): 실제 이전 설치 프로필의 `connections.dpapi` 가져오기, 이전 편집기의 내보내기 v2 파일. 업무 삭제 명령이 없어 업무 삭제 시 기록 정리는 해당 없음.
- **N014:** 기존 근거의 글상자 선택 복원에 더해 기록 손상 복구·업무 분리·수명을 시험으로 덮었다. 남은 것: nr18-selection 세션의 그룹·깊은 그룹 글상자 작업, 한글 대조(후속 환경).
- **N015:** 기존 근거의 2–4개 순서 선택에 더해 `rectangle-set` 기록의 손상 복구·분리·수명을 덮었다. 남은 것: 인수 조건의 2–32개 벡터 도형·중첩 그룹 순서 선택(선택 기능 쪽 작업), 한글 대조.
- **N017:** 환경 키 목록·측정 시트·화면 상태 기록(1–2차)과 새 프로세스 창 위치·업무 패널 시험. 남은 것(외부 환경): 한글 2024 기본값·수명 실측, 물리 다중 모니터·DPI 이동.

## 12차(시험 실패 수정)

- 통합 `09f0e76b7`에서 `g099_root_footnote_continued_on_the_next_page_in_both_formats`가 실패했다("Hwp: no searched note size went on to exactly one next page").
- 원인: 고정 엔진은 각주를 쪽 사이로 나누는 조각을 저장된 HWP5 쪽 나눔(원본 한컴 파일의 줄 정보)에서만 만든다. 그 밖에서는 넘치는 각주를 다음 쪽으로 통째 옮긴다(`typeset/notes/footnotes/body.rs`, `boundary.rs`). 시험이 합성한 각주는 어느 크기에서도 나뉘지 않는다.
- 수정(제품 그대로): 시험은 이제 모든 크기·두 형식에서 거절 경로를 단언한다.
  - 표시가 없는 쪽은 읽지 않는다.
  - 표시 쪽은 전체 원문이나 거절만 돌려준다.
  - 통째 옮겨진 각주는 표시 쪽에서 거절한다.
  - 실제로 두 쪽에 나뉜 경우가 나올 때만 전체 읽기를 요구하고 앱 시험 원본을 내보낸다.
  - 앱 Win32 시험의 이어지는 각주 절은 그 원본이 있을 때만 돈다.
- 남은 것(외부 환경): 각주가 실제로 나뉜 원본 한컴 HWP5 파일로 이어지는 각주 읽기를 확인하는 것.

## 13차(R06·G006·G116 검증 시험)

통합 `7b9ea39ba`를 합친 뒤 작성했다. 빌드·테스트는 실행하지 않았다. 새 시험은 모두 공개 저장 포트를 쓰는 라이브러리 시험이며, 새 프로세스 확인은 같은 시험 실행 파일을 자식 프로세스로 다시 띄워 한다(기존 `work_root_isolated_and_reopened_in_another_process`와 같은 방식). Win32 창 시험은 이번에 추가하지 않았다.

- **R06**(`5365c9f0b`, `workspaces/store_state_tests.rs`, 모듈 `workspaces::store::state_tests`)
  - `r06_another_process_updates_one_workspace_without_overwriting_the_others`: 다른 프로세스가 한 업무의 이름·채팅만 바꾸면 다른 업무는 그대로다. 미리 연 핸들은 `StaleState`로 거절되고 캐시를 유지하며, 다시 읽은 뒤 같아진다. 다른 업무의 채팅에는 닿지 않는다.
  - `r06_damaged_snapshot_is_refused_and_the_store_recovers_once_the_file_is_restored`: 손상·새 판 파일은 읽기·쓰기 모두 거절되고 캐시·파일이 그대로다. 중단된 저장의 임시 파일은 무시한다. 파일이 복원되면 같은 핸들이 다시 읽고 쓴다.
- **G006**(`04ca32845`, 같은 파일)
  - `g006_chats_are_kept_per_workspace_and_reopen_in_a_new_process`: 업무별 채팅 생성·전환·비활성 채팅 이름 변경·채팅별 메시지가 새 프로세스에서 그대로이고, 다시 열기는 읽기만 한다. 다른 업무로 채팅 명령은 거절한다.
  - `g006_a_stale_chat_rename_is_refused_and_lands_after_refresh_without_losing_messages`
- **G116**(`37f72d67e`, `view_preferences_representative_fonts_g116_tests.rs`, 모듈 `view_preferences::representative_fonts::g116_tests`)
  - `g116_representative_fonts_reopen_in_a_new_process_and_stay_out_of_document_stores`: 일곱 언어 선택과 확인된 글꼴 종류가 새 프로세스에서 그대로다. 문서·업무별 보기 저장소는 읽지도 쓰지도 못한다.
  - `g116_damaged_representative_fonts_are_set_aside_for_a_new_choice_and_a_newer_schema_is_kept`
  - 제품 보완: 지금까지 대표 글꼴 파일이 손상되면 저장도 영구히 실패했다. `ViewPreferencesStore::set_aside_damaged_representative_fonts`를 더했다. 손상 파일을 `representative-fonts.json.damaged-<16진>`으로 옮기고 바이트를 남기며, 새 판은 그대로 둔다. 글꼴 메뉴의 "대표 글꼴 저장"이 손상 파일일 때만 이를 거쳐 새 선택을 저장한다(`window_body_font.rs`).
- 기존 시험 이름은 바꾸지 않았다(`reopens_independent_workspaces_threads_and_messages`, `corrupt_or_oversized_snapshots_are_rejected_without_resetting_state`, `representative_fonts_g116_conflicts_retry_and_document_history` 등이 같은 경로를 계속 덮는다).

## 14차(A021·G035 Agent 연결)

통합 `963dd78f1`을 합친 뒤 구현했다. 빌드·테스트는 실행하지 않았다.

- **A021(`32de56347`).**
  - 빠진 부분: 모델 제안(`model_job`)·로컬 검토(`agent_edit_controller`)·승인 재확인·한 번의 적용은 제품 코드에 이미 있었다. 그러나 OpenAI 빈 머리말·꼬리말 만들기 제안 메뉴 `ModelCreateHeader = 1865`·`ModelCreateFooter = 1866`이 `#[cfg(test)]`로만 존재했다. 메뉴 표 시험도 "게시하지 않음"을 단언했고, 루프백 시험은 내부 명령으로 우회했다.
  - 구현: 두 ID를 제품 메뉴에 게시했다("OpenAI 빈 머리말/꼬리말 만들기 제안…", 로컬 검토 항목 바로 앞). 분기의 `#[cfg(test)]`를 뺐고, 메뉴 ID 표에 넣었으며, 단언을 "설치됨"으로 바꿨다. 루프백 시험 도우미가 이제 실제 `WM_COMMAND`로 들어간다(기존 `native_openai_a021_creates_empty_header_or_footer_both_formats`도 같은 경로). 공용 미응답 대화상자 감시를 `exercise_creation`에 붙였다.
  - 새 시험:
    - `a021_agent_creation_menu_items_are_installed_beside_the_local_review`(메뉴 표)
    - `a021_agent_published_menu_proposes_reviews_and_applies_one_undoable_creation_both_formats`(루프백, `model-loopback-tests`)
- **G035(`116687b6b`).**
  - Agent 쪽 연결의 뜻: 복원한 미저장 초안이 대기 중이던 AI 편집을 되살리거나 거절하는 것. 제품 경로는 바꾸지 않았다. 적용 소비 시 문서·탭·리비전 재확인이 이미 이를 거절한다. 이를 시험으로 묶었다.
  - `g035_agent_pending_apply_is_refused_after_a_restored_draft_replaces_the_tab`: 승인된 Agent 적용이 대기열에 있는 동안 미저장 초안이 같은 탭을 대체하면, 도착한 적용은 아무것도 바꾸지 않는다. 초안은 자기 미저장 편집과 미저장·미연결 상태를 유지하고 원본 파일은 그대로다. HWP·HWPX.
  - `g035_agent_applied_edit_returns_from_its_draft_unsaved_and_without_history`: 적용된 Agent 편집이 자동 복구 초안에 담겨 새 창에서 미저장·미연결 문서로 돌아온다. 실행 취소 이력은 돌아오지 않고, 저장·재열기하면 만든 머리말이 있다. HWP·HWPX.
  - 편집은 로컬 Agent 검토(빈 머리말 만들기)를 썼다. 공급자 제안과 같은 검토·승인·적용 경로다. 편집기 창 클래스는 한 번에 하나만 등록되므로 재시작은 첫 창을 닫은 뒤 새 창으로 대신했다.
- 남은 것: 모델 요청이 진행 중(작업자 응답 전)일 때 초안이 탭을 대체하는 경우의 루프백 시험. 응답 도착 시 같은 재확인으로 거절될 것으로 보이나 이번에 시험으로 묶지 않았다.

## 15차(A021 병합 확인·창 시험)

통합 `222229d42`를 합친 뒤 작업했다. 빌드·테스트는 실행하지 않았다.

- **병합 확인(`45be125b6`).**
  - `document_menu.rs`의 1864(nr16-commands가 이름을 바꾼 "OpenAI 빈 본문 구역 삭제 제안…")·1865·1866 순서와 ID 표가 내 시험(`a021_agent_creation_menu_items_are_installed_beside_the_local_review`)의 가정과 맞음을 확인했다.
  - 실제 결함 하나를 고쳤다. 14차에서 `run_unpublished_story_creation`을 지울 때 상속 머리말 거절 확인의 두 번째 호출(`window_agent_story_creation_test.rs:440`)을 놓쳐 합본이 컴파일되지 않을 상태였다. 그 확인을 게시된 메뉴 ID(`ModelCreateHeader/Footer`)로 보내도록 바꿨다.
  - G035 시험이 쓰는 미리보기·복구·감시·검토 도우미는 병합 후에도 그대로다.
- **창 시험(`a021`).**
  - `a021_agent_window_menu_declines_then_approves_and_undoes_one_creation_both_formats`(`model-loopback-tests`, 일반 함수 데스크톱 클로저, 공용 감시).
  - 머리말·꼬리말 각각과 HWP·HWPX에서 다음을 확인한다.
    - 게시된 메뉴 1865/1866 → 루프백 제안 → 로컬 검토 거절 1회(적용 없음, 리비전 그대로) → 승인 1회(적용 1회, 리비전 +1, 빈 직속 선언 표시)
    - 사본 저장·재열기로 결과 확인
    - 실행 취소 1회로 제거, 원본 파일 그대로
  - G035는 메뉴 명령을 추가하지 않아 해당 없다.

## 16차(R14 이전 모델 키 시험 운전자)

- 통합 `3093763fc`에서 감시가 미응답 상자 "이전 모델 키 가져오기"를 20초 뒤 닫았다(제목·클래스·스레드는 감시가 본 그대로라 운전자 검색 조건과 같다).
- 원인으로 본 것: 운전자가 메뉴 명령 시작 시점부터 6초 기한을 세고 기한이 지나면 스스로 멈췄다. 메시지 상자는 모달 루프가 처음 한가해질 때에야 보이므로, 보호 파일 읽기(DPAPI)가 느리면 첫 타이머 틱이 아직 보이지 않는 상자를 지나 기한을 넘겨 멈출 수 있다. 상자 보유자는 창 자신이고(TaskDialog 아님), 제목도 정확히 같다.
- 수정(`edc096f22`): 다른 자격증명 시험(`window_provider_credential_test.rs`의 저장 확인 운전자)처럼 기한 없이 상자가 생길 때까지 찾는다. 보이기 전 상자도 답한다. 기다림의 상한은 공용 감시(20초)가 맡는다.

## 교차 검토(arch-facade 12-01 시험)

통합 `0d1c87e2d`를 합친 뒤 읽기만으로 검토했다. 빌드·테스트는 실행하지 않았다. 대상은 arch-facade가 12-01에 추가한 시험 30개다.

- **검토한 시험**
  - R05 5개: `recovery_scope.rs` 2, `host_protected_conversion.rs` 1, `tests/r05_save_stages.rs` 2
  - G035 3개, N044 4개: `tests/nr17_recovery_lifecycle.rs`, `src/auto_recovery_g035_test.rs`
  - G090·G096·G105 각 1개, G097 2개: `tests/nr17_overlap_lifecycle.rs`
  - N046 4개: `tests/n046_paragraph_direction_files.rs`
  - G068–G070 Agent 시험 6개: `src/preview/g06x·g070_*_test.rs`, 공용 `agent_port_harness_test.rs`
  - G068–G070 창 시험 3개: `window_agent_nr17_section_tabs_test.rs`, `window_agent_g070_rewrite_test.rs`
- **확인한 항목**
  - 메서드 이름·서명, 오류 변형, 고정 시료 구조, 호스트 간 `DocumentVersion` 비교, 데스크톱 도우미 클로저, 감시, 기능 게이트를 확인했다.
  - 호스트나 재열기를 넘는 버전 비교는 없다. 창 시험의 데스크톱 클로저는 아무것도 붙잡지 않고, 세 시험 모두 공용 감시를 쓴다.
  - 기능 게이트도 맞다. 창 시험은 `native-isolated-desktop-tests`와 `model-loopback-tests` 아래에 있다. 실패 렌더 주입(`FAIL_NEXT_SECTION_TABS_RENDER`)은 `all(test, native-isolated-desktop-tests)` 아래에 있다.
- **고친 시험 1개(`f1d8505fe`)**
  - 대상: `g068_agent_render_failure_keeps_the_shown_page_and_both_history_stacks_in_both_formats`
  - 원인: 승인 적용 전에 실행 취소·다시 실행 4회가 있다. 이 4회도 각각 새 리비전을 만든다(`Editing::restore`가 `version.next()`). 그래서 적용 리비전은 `version.revision + 1`이 아니라 `+5`이고, 단언이 실패한다.
  - 수정: 제안 직전 버전과 비교하게 바꿨다.
- **의심 제품 결함:** 없음.
- **환경·실행 위험(시험 오류 아님)**
  - 저장 거절 시험(r05 검증 저장, n044 공유 거부)은 임시 볼륨의 Transactional NTFS가 필요하다. 없으면 `AtomicSaveUnavailable`이 난다.
  - n044 최신 초안 순서는 50 ms보다 세밀한 수정 시각이 필요하다(NTFS 충족).
  - 자식 프로세스 시험은 표지 파일을 각 60초까지 기다린다.
  - `g090_blank_tail_after_object_only_tables_keeps_live_snapshot_and_repeated_saves`는 읽기만으로 결론을 낼 수 없다. 비우기·나누기로 생긴 빈 문단 두 개를 포함한 문서에서 다음 세 가지가 실행 중 문서와 같은지는 기존 시험이 증명하지 않는다.
    - 재열기·복구·새 프로세스의 쪽과 캐럿
    - 재열기 후 HWP 재인코딩 바이트
    - 두 빈 문단의 X 원점(나눈 문단의 다음 스타일 들여쓰기)
  - 실패하면 공용 `lifecycle`의 재열기 비교(`observe(...) == live`, "reopened encoding")부터 본다.

## 교차 검토 2(nr21-diff-view 12-02 커밋)

통합 `8d35ffcbf`를 합친 뒤 읽기만으로 검토했다. 빌드·테스트는 실행하지 않았다. 대상은 nr21-diff-view가 12-02 0시 이후 커밋한 7개다.

- 커밋: `6b3e5b124`, `8eda70b7b`, `b72a7208b`, `37c72792a`, `95efc8fab`, `c13044fd9`, `8fbcb4c09`
- 시험 11개:
  - 라이브러리 2: `g084_agent_strict_tool_replies_decode_with_every_field_present`, `n033_agent_step_run_holds_the_next_turn_until_the_review_is_decided`
  - 참고 질문 창 3: G084, N033, G126
  - N029 2
  - N024 메뉴 1
  - N031 창 3
- **메뉴 2311(참고 파일 질문)**
  - ID 2311은 `ModelReferenceQuestion` 하나뿐이다. 메뉴 표, ID 표 시험, 디스패치 모두 같은 값이다.
  - `from_window_message`는 `MENUS`에서 찾으므로 별도 대응표가 없다. 메뉴 항목 수를 고정한 시험도 없다.
- **`ReferenceRun` 분리.** 이름·서명·파생 트레이트가 맞다.
  - `ModelFailure`가 `Copy`라 `map_err(|failure| *failure)`가 컴파일된다.
  - `ReferenceStep`의 `Eq`는 `ReferenceRunOutcome`, `Evidence`, `ModelFailure`가 모두 `Eq`라 성립한다.
  - 기존 `run_reference_question`은 같은 순서로 위임한다.
- **창 흐름(`window_reference_question_agent.rs`)**
  - 발췌 승인 상자와 답 상자를 여는 동안 실행은 슬롯 밖에 있다. 그래서 `agent_loop` 빌림을 들고 있지 않다.
  - `next_reference_turn`은 `set_notice`와 `end_reference_question` 전에 `slot`을 놓는다.
  - 쓰는 창·모델 API(`confirm_scoped_model_request` 6인자, `strict_turn_port`, `agent_turn`, `ApprovedModel::request`, `present_model_response`)는 모두 존재하고 보이는 범위도 맞다.
- **창 시험**
  - 데스크톱 클로저는 아무것도 붙잡지 않는다(`fn(usize)`). 세 시험 모두 공용 감시를 쓰고, 모달 훅 실패도 보고한다.
  - 기능 게이트가 맞다: `model-loopback-tests`, 그리고 고르기 훅의 `native-isolated-desktop-tests`.
  - 다음은 기존 시험·제품과 같다: 정책 업로드 이름(`reference_excerpt`), 답 상자 제목(`OpenAI 응답`), 승인 운전자가 넣는 질문(`합성 질문`), 리터럴·순위 발췌 모양, Word 문단 서수와 Excel 셀 위치.
  - 실행마다 새 `TemporaryReferences` 색인을 쓰므로, 같은 파일을 두 번 붙여도 충돌하지 않는다.
- **수정 커밋**
  - N029: 공용 `turn_data`로 바꿨다. 지운 `observation`을 부르는 곳은 남지 않았다.
  - N024: 창 소멸이 `PostQuitMessage`를 부르므로 `WM_QUIT` 제거 확인이 성립한다. 감시는 첫 창을 놓기 전에 끝내고 새 창에서 다시 시작한다. 한 스레드에 감시가 둘 겹치지 않는다.
  - N031: 시험마다 창 하나에 감시 하나다. Undo 뒤 버전은 새로 읽거나(`document_version()`) 적용된 경우를 비교에서 뺀다.
- **수정한 시험:** 없음.
- **의심 제품 결함:** 없음.
- **실행 위험**
  - G084·N033 창 시험은 승인 운전자가 넣는 질문 `합성 질문`이 시료의 "합성 질문 근거" 줄과 순위로 맞아야 시작한다. 운전자의 기본 질문이 바뀌면 시작 단계에서 근거 없음으로 끝난다.
  - 세 시험은 `#[ignore]`라 무시 시험 실행에서만 돈다.

## 17차(R14 이전 모델 키 시험 운전자 2)

- 통합 `9c0784a0a`(22b회차)에서도 같은 실패가 났다. 공용 감시가 "이전 모델 키 가져오기" 상자를 20초 동안 보고 닫았다. 상자는 있었지만 시험 운전자는 답하지 않았다.
- 확인한 것
  - 상자는 메뉴 명령의 `MessageBoxW`가 창 스레드에서 띄운다. 운전자 타이머도 같은 창에 걸려 있고, 같은 방식인 감시 타이머는 그 모달 루프 안에서 실제로 돌았다.
  - 1단계(연결 파일 없음)는 상자를 띄우지 않는다. `MACRO_TEST_PROFILE`이 같은 스레드에 있고, 파일이 없으면 `review`가 거절한다.
  - 타이머 0x714는 다른 타이머와 겹치지 않는다. 찾는 방식(같은 스레드의 `#32770`, 같은 제목)도 감시와 같다.
- 차이는 답하는 시점과 방식이었다.
  - 16차 운전자는 상자가 생기자마자, 보이기 전이라도 `WM_COMMAND`를 한 번 보냈다. 그 뒤 답과 타이머를 지워 다시 시도하지 않았다.
  - 감시는 보이는 상자에만 명령을 게시(`PostMessageW`)하고 그 방식으로 상자를 닫았다.
  - 그래서 보이기 전 상자에 보낸 명령이 받아들여지지 않았다고 본다(실행으로 확인하지 못함).
- 수정(`42e7bf022`)
  - 운전자는 감시와 같은 조회로 보이는 상자만 찾는다.
  - 버튼 명령을 게시하고, 그 버튼이 없으면 그 결과로 `EndDialog`한다.
  - 메뉴 명령이 끝날 때까지 틱마다 다시 답한다. 상자에 답했는지는 따로 기록해 확인한다.
  - 기다림의 상한은 계속 공용 감시(20초)가 맡는다.

## 18차(23회차 보기 상태 창 시험 2건)

통합 `9980d451e`를 합친 뒤 고쳤다. 빌드·테스트는 실행하지 않았다.

- **`s014_s015_native_zoom_limits_and_corrupt_document_view`(`ed165898d`)**
  - 원인은 내 `f58ab4f0d`다. 문서를 열 때 아무 버전도 읽을 수 없는 보기 기록(`{"version":1,"view":` 같은 JSON 아닌 기록)을 `<이름>.damaged-<SHA-256 앞부분>`으로 옮긴다. 바이트는 그대로 둔다. 그래서 `load()`가 손상 오류 대신 빈 기록을 주고, 다음 저장이 같은 자리에 새 기록을 쓴다.
  - 이 동작은 R14·N014·N015 의도대로다. 손상 기록이 자리를 차지하면 그 문서의 보기는 다시 저장되지 않는다.
  - 시험이 확인하는 것을 바꿨다. 옮긴 사본이 하나이고 손상 바이트 그대로인지, 같은 자리의 새 기록이 FitPage로 읽히는지, 원본 문서가 그대로인지를 본다.
- **`native_startup_view_rejects_source_replacement_during_approval`(`9f711853a`)**
  - 원인은 보기 기록 변경이 아니다. 승인 직후 훅이 `pwsh.exe`(PowerShell 7)를 실행하는데, 이 PC에는 PowerShell 7이 없다. 그래서 실행 결과가 `NotFound` 오류였고 2320행의 두 번째 `unwrap`에서 멈췄다. 훅은 꺼낸 즉시 실행되므로 결과 자체는 있다.
  - 수정
    - 다른 시험처럼 Windows PowerShell 5.1(`powershell.exe`)로 돌린다.
    - 5.1에는 덮어쓰는 `File.Move`가 없다. 그래서 같은 동작인 `MoveFileExW(MOVEFILE_REPLACE_EXISTING)`를 `Add-Type`으로 부르고, 실패 코드 5·32를 그대로 기대한다.
    - C# 선언은 환경 변수로 넘긴다. 명령줄에 큰따옴표가 없게 하려는 것이다.
    - 5.1이 .NET 예외를 감쌀 수 있으므로 공유 위반(32)은 예외나 그 내부 예외에서 읽는다.
