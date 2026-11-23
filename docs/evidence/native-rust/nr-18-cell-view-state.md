# NR-18 작업 09 · 표 셀과 중첩 셀 위치 저장

G028·G029의 저장 포트는 `jueony_editor_native::view_preferences`에서 제공한다.

## 작업 01 연결 계약

- `ViewPreferencesStore::open_document(&profile_dir, workspace_id, &canonical_document_path)`로 저장소를 연다. 현재 모델과 일치하는 파일 또는 복구 체크포인트의 정확한 바이트를 `store.cell_document_fingerprint(&bytes) -> Result<CellDocumentFingerprint, ViewPreferencesError>`에 넘긴다. 지문은 프로필·업무·문서 저장 대상과 바이트에 결합된다. 프로필이나 문서 경로를 옮기면 이전 위치를 적용하려면 별도 이전 정책이 필요하다.
- 본문 직속 셀의 커서는 `StoredCellSelection::capture_root_caret(fingerprint, position: CellTextPosition, &resolver)`로 만든다. 표와 셀 블록은 `StoredCellSelection::capture(fingerprint, table: CellTablePath, location: CellViewLocation, &resolver)`를 사용한다. `CellTablePath::new(root: TableAddress, owners: &[NestedTableOwner])`의 `owners`는 바깥쪽에서 안쪽 순서다. 각 단계는 다음 표를 소유한 셀의 행·열과 셀 내부 문단·컨트롤의 0 기반 인덱스를 기록한다. 중첩은 최대 8단계다.
- `CellViewLocation::Caret { cell: CellCoordinate, paragraph: u32, byte: u32 }`의 `byte`는 셀 문단의 UTF-8 바이트 위치다. `CellViewLocation::Block { anchor: CellCoordinate, focus: CellCoordinate }`는 같은 대상 표의 셀 블록이며 두 끝점의 순서를 유지한다.
- `CellViewResolver::contains_cell(&self, table: &CellTablePath, cell: CellCoordinate) -> bool` 및 `cell_paragraph(&self, table: &CellTablePath, cell: CellCoordinate, paragraph: u32) -> Option<&str>`는 같은 모델 리비전에서 제공한다. 구현체는 루트와 모든 소유 단계를 정확히 따라간 뒤 정규 셀 좌표를 확인한다. 셀 문단은 전체 텍스트를 전달한다. 일치하는 경로를 찾을 수 없으면 실패를 반환한다.
- `store.save_document_cell_state(&loaded, view, scroll, selection) -> Result<VersionedViewPreferences, ViewPreferencesError>`는 배율·스크롤·셀 선택을 한 번에 저장하고 기존 본문 선택을 지운다. `save_document_state`는 반대로 셀 선택을 지운다. 배율 전용 `save`는 기존 선택을 유지한다.
- `loaded.cell_selection() -> Option<&StoredCellSelection>`에서 읽은 상태를 `selection.restore(current_fingerprint, &resolver) -> Result<(&CellTablePath, CellViewLocation), ViewPreferencesError>`로 검증한다. 성공하면 `path.root()`와 `path.owners()` 및 위치를 편집기 상태에 적용한다. 빈 소유 경로의 커서는 기존 `CellParagraph`와 `CellTextPosition`으로 조립할 수 있다. 중첩 경로와 셀 블록은 편집기 적용 시 모델 리비전을 다시 확인한다.

## 실패와 호환성

| 오류 | 발생 조건 |
| --- | --- |
| `DocumentChanged` | 파일 바이트 또는 프로필·업무·문서가 다르다. 경로 해석 전에 거절한다. 배율과 스크롤은 사용할 수 있다. |
| `InvalidCellPath` | 중첩 단계나 주소 한도를 초과했거나, 소유 경로·셀 좌표·문단이 현재 모델과 맞지 않는다. 문단 길이 변경, 범위 초과 또는 UTF-8 문자 중간 위치도 포함한다. |
| `Conflict` | 기대 리비전 또는 저장 대상이 다르거나, 다른 대상의 셀 상태 파일을 복사해 왔다. |
| `CorruptSnapshot`, `TooLarge` | 구조가 잘못됐거나 크기 한도를 초과했다. 원래 스냅샷을 보존한다. |
| `InvalidEntry` | 시작 보기 저장소에서 셀 지문을 만들거나 셀 상태를 저장하려 했다. |

기존 스키마 1·2는 셀 선택 없이 읽는다. 셀 선택을 저장한 문서만 스키마 3을 사용하며 최대 2,048바이트다. 문서 원본과 셀 텍스트는 변경하거나 상태에 복사하지 않는다.

## 실제 엔진 연결

`Jueony::cell_view_resolver(version: DocumentVersion) -> Result<EngineCellViewResolver<'_>, DocumentError>`를 호출해 현재 열린 리비전과 연결한다. 닫힌 문서는 `DocumentNotFound`, 편집 전 리비전은 `StaleVersion`이다. 반환값을 기존 `StoredCellSelection::capture`와 `restore`에 전달한다. 복원 결과를 적용하기 전에 `CellTablePath`를 복제한 뒤 읽기 전용 리졸버의 대여를 끝낸다.

리졸버는 `rhwp-wrap`을 통해 본문 표에서 시작해, 각 단계의 정확한 셀 시작 좌표·셀 문단·표 컨트롤을 순서대로 따라간다. 셀 블록에는 실제 셀의 시작 좌표를 사용한다. 셀 커서에는 병합되지 않은 단일 셀과 다른 컨트롤을 포함하지 않는 문단을 사용한다. 파일을 다시 읽거나 편집하지 않는다.

실제 문서 회귀 테스트 `view_preferences::tests::real_nested_cell_paths_restore_in_hwp_and_hwpx`는 두 단계 중첩 표가 있는 HWPX 픽스처를 연 뒤 고정 엔진에서 HWP로 저장하고 두 형식을 각각 다시 연다. 합성 픽스처는 `narrow-table.hwpx`의 표를 두 번 복제해 바깥 표의 (0, 1) 셀과 그 안쪽 표의 (1, 0) 셀에 넣고, 가장 깊은 표의 (0, 0) 셀에 `중첩 셀🙂`을 배치한 것이다.

`cargo test --offline --locked --jobs 2 --lib --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-nr18 --target x86_64-pc-windows-gnu view_preferences::tests`에서 8건이 통과하고 실패는 0건이었다. 별도 실행 대상으로 표시된 1건은 상위 테스트에서 통과했다. 양쪽 형식에서 셀 커서와 방향 있는 블록을 저장 후 복원했다. 가짜 셀·문단·컨트롤, 편집 전 리비전, 파일 변경에 따른 지문 불일치를 거절했고 원본과 스냅샷의 바이트를 보존했다. 로그는 `build/rhwp-wrap/nr18-real-cells.log`에 있다.

## 검증 범위

Windows 표적 하네스에서 임시 프로필과 합성 파일을 사용했다. 루트 셀 커서, 두 단계 중첩 셀 커서, 방향이 있는 셀 블록, 부적합한 소유 경로·셀·UTF-8 위치, 오래된 파일 지문, 동일 바이트의 다른 문서·프로필, 리비전 충돌 및 손상 파일 보존을 확인했다.

`cargo test --offline --locked --jobs 2 --manifest-path build/nr18-state-harness/Cargo.toml --target x86_64-pc-windows-gnu`에서 21건이 통과했다. 실패는 0건이며 별도 실행 대상으로 표시된 1건도 상위 테스트가 실행해 통과했다. 로컬 로그는 `build/nr18-state-harness/g028-g029.log`에 있다.

## 작업 01 Win32 통합

비공개 Win32 데스크톱에서 HWP와 HWPX의 두 단계 중첩 셀을 클릭해 캐럿을 선택했다. 문서를 다시 열어 캐럿을 복원한 뒤 F5와 방향키로 같은 쪽의 두 셀 블록을 만들고 다시 열어 복원했다. 두 원본 파일의 바이트를 대조했다. 중첩 캐럿과 셀 블록은 보기·선택 상태로 표시한다.

로컬 증거는 build/rhwp-wrap/nested-cell-win32.log와 build/rhwp-wrap/nested-cell-library.log에 있다.
