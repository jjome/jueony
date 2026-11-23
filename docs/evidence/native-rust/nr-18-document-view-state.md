# NR-18 작업 09 · 문서별 스크롤과 본문 선택 저장

G026·G027의 저장 포트는 `jueony_editor_native::view_preferences`에 있다. 작업 01이 Windows 창에서 문서의 열기·전환·종료 시점에 이 포트를 호출한다.

## 저장과 복원

1. `ViewPreferencesStore::open_document(&profile_dir, workspace_id, &canonical_document_path)`로 프로필·업무·문서에 해당하는 저장소를 연다. `load() -> Result<VersionedViewPreferences, ViewPreferencesError>`의 반환값은 다음 저장의 기대 리비전으로 유지한다. `document_state() -> Option<DocumentViewState>`로 저장 내용을 읽는다.
2. `DocumentViewState { view: ViewPreferences, scroll: Option<DocumentScroll>, selection: Option<StoredBodySelection> }`를 `save_document_state(&loaded, state) -> Result<VersionedViewPreferences, ViewPreferencesError>`에 전달한다. 반환된 리비전으로 기대 리비전을 갱신한다. 기존 `save(&loaded, view)`는 배율만 변경한다.
3. `DocumentScroll::new(x: f32, y: f32) -> Result<DocumentScroll, ViewPreferencesError>`는 유한한 0 이상의 DIP 오프셋을 받는다. 저장한 배율을 적용하고 레이아웃과 뷰포트 크기가 확정되면 `saved_scroll.clamped(maximum_scroll) -> (f32, f32)`를 호출해 화면에 적용한다.
4. 선택을 저장할 때는 열린 모델과 일치하는 파일 또는 복구 체크포인트의 전체 바이트를 `DocumentContentFingerprint::of(&bytes)`에 전달한다. 파일의 바이트와 모델이 일치함을 확인할 수 없으면 선택을 생략한다. `StoredBodySelection::capture(fingerprint, anchor: TextPosition, focus: TextPosition, paragraph_text)`에 커서의 앵커와 포커스를 순서대로 전달한다. 커서는 양 끝이 같다. `paragraph_text`의 시그니처는 `FnMut(Paragraph) -> Option<&str>`이며, 같은 모델 리비전의 전체 본문 문단을 반환한다. 화면 표시용 말줄임 텍스트를 전달하면 위치 검증에 실패할 수 있다.
5. 저장한 선택에 `selection.restore(current_fingerprint, paragraph_text) -> Result<(TextPosition, TextPosition), ViewPreferencesError>`를 호출한다. 앵커와 포커스를 반환 순서대로 적용하면 역방향 선택이 유지된다. 문서 지문을 확인한 후 각 끝점에서 문단의 전체 바이트 길이와 UTF-8 경계를 검사한다. 모델 리비전 확인은 호출 시점과 적용 시점에 창에서 수행한다.

## 오류와 파일 호환성

| 오류 | 발생 조건과 창에서의 처리 |
| --- | --- |
| `InvalidScroll` | 음수 또는 유한하지 않은 오프셋. 현재 레이아웃에서 스크롤 값을 다시 읽는다. |
| `DocumentChanged` | 현재 문서의 지문이 저장 지문과 다름. 선택 적용을 생략한다. 스크롤과 배율은 사용할 수 있다. |
| `InvalidBodyPosition` | 문단을 읽을 수 없거나 길이가 달라졌거나 범위를 벗어남. UTF-8 문자 중간 및 저장 주소의 32비트 범위 초과도 포함한다. 선택 적용을 생략한다. |
| `Conflict`, `Busy` | 리비전 또는 대상 불일치, 다른 쓰기 작업 진행 중. 기존 파일을 보존하고 다시 읽어 충돌을 해결한다. |
| `CorruptSnapshot`, `TooLarge`, `UnsupportedSchema(u32)` | 손상, 크기 제한 초과, 알 수 없는 버전. 원본을 보존하고 창 기본값을 사용한다. |
| `InvalidDirectory`, `InvalidEntry`, `GenerationExhausted`, `Io(io::Error)` | 프로필·경로, 저장 한도 또는 운영체제 오류. 시작 보기 저장소로 문서 상태를 저장하려는 경우도 `InvalidEntry`다. |

시작 보기와 기존 문서 배율 파일은 스키마 1이다. 기존 문서 배율 파일은 스크롤과 선택이 없는 상태로 읽는다. 스키마 2는 문서 저장소에 쓰며 배율·스크롤·선택을 한 리비전으로 게시한다. 선택에는 문서 지문과 두 끝점의 주소 및 문단 길이만 들어간다. 본문 텍스트는 저장 파일에 포함되지 않는다. 시작 보기는 512바이트, 문서 상태는 768바이트로 제한한다.

## Windows 표적 검사

`cargo test --offline --locked --jobs 2 --manifest-path build/nr18-state-harness/Cargo.toml --target x86_64-pc-windows-gnu`에서 20건 통과, 0건 실패했다. 별도 실행 대상으로 표시된 1건도 상위 테스트에서 실행해 통과했다. 로컬 하네스는 실제 저장 모듈과 편집기 도메인 타입을 불러오고 문서 엔진을 요구하는 연결 폴더 테스트는 제외한다. 로그는 `build/nr18-state-harness/g026-g027.log`에 있다.

- 같은 문서의 서로 다른 업무별 배율·스크롤, 활성 채팅, 역방향 본문 선택을 새 테스트 프로세스에서 읽었다.
- 합성 파일에서 긴 한글 문단과 실제 말줄임 문자를 보존했다. 화면에서 줄인 문단, 범위 초과, UTF-8 문자 중간, 파일이 변경된 뒤의 선택을 거절했다.
- 새 프로필은 같은 업무 ID·문서 경로에서도 원본 상태에 접근하지 않았다. 스키마 1 호환, 스키마 2 손상·크기 초과, 다른 리비전과 대상의 저장 충돌을 확인했다.

## 작업 01 Win32 통합

파일을 열 때 활성 업무와 현재 프로필을 탭에 연결한다. 탭을 전환하거나 닫을 때, 파일을 바꾸기 전, 저장을 마친 뒤 해당 연결의 기대 리비전으로 보기 상태를 저장한다. 새 이름으로 저장하면 탭의 업무를 유지하고 새 파일 경로를 사용한다. 파일이 없는 탭과 복구 초안은 메모리에만 보기 상태를 유지한다. 활성 업무가 없는 경우에는 시작 보기와 탭의 메모리 상태를 사용한다.

파일 저장소가 확인한 원본 전체 바이트의 지문을 사용한다. 저장되지 않은 편집과 표 셀 선택은 문서 선택 파일에 기록하지 않는다. 파일이 바뀐 경우 기존 배율과 스크롤을 적용하며 선택은 처음 위치에서 시작한다. 충돌이 발생하면 더 최신인 저장본을 덮어쓰지 않는다.

격리 데스크톱의 `native_document_view_restores_only_for_the_bound_file_and_workspace`는 첫 쪽 렌더링, 시작 보기 메뉴, 최근 문서 메뉴의 열기 경로, 다른 파일과 업무의 상태 분리, 역방향 선택과 TSF 캐럿, 내용 변경 후 선택 폐기, 다른 쓰기 작업과의 리비전 충돌을 검사한다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests -- --test-threads=1
```

이번 실행은 고정 엔진의 검증된 Windows GNU 캐시를 사용했다. 래퍼·편집기 라이브러리·앱은 배정 worktree의 현재 소스에서 빌드했다. 로컬 재현 스크립트 `build/rhwp-wrap/tabs-integration-rustc.ps1 -Tag 09 -LibraryTests`는 세 검사 바이너리를 빌드한다. `tabs-09-production.log`, `tabs-09-tests.log`, `tabs-09-library.log`에 결과를 남겼다.
