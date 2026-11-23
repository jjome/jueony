# NR-13 · A028 일반 본문 구역 나누기

`rhwp_wrap::Document::insert_section_break(at)`는 가로쓰기 단일 단 구역의 일반 본문 문단 내부를 UTF-8 경계에서 나눈다. 새 구역은 기존 구역의 용지와 여백을 이어받으며 쪽과 개체 번호는 이어서 계산한다. 성공 시 편집 결과의 `insertion_end`는 새 구역의 첫 문단 시작이다. 기존 구역 정의, 주변 구역, 스타일과 자산을 포함한 문서 리소스 상태를 확인하고 조건을 어기면 되돌린다.

Windows GNU Rust 1.93.1 래퍼 테스트의 `section_break` 필터로 HWP와 HWPX 재열기를 확인했다. 테스트는 문단 분할, 새 구역의 캐럿 위치와 용지 설정, 직접 적용한 굵게, 이동한 주변 구역의 쪽 레이아웃 및 잘못된 UTF-8 위치의 원본 보존을 검사한다. 시험 실행 방식은 [쪽 나누기 검증](nr-13-page-break.md)에 기록했다. 로그는 `build/rhwp-wrap/nr-13-section-break-cache.log`에 있다.

## 편집기 도메인 호출

`insert_section_break(version, at)`는 현재 문서 리비전과 본문 문단의 UTF-8 바이트 위치를 받는다. 성공 시 한 리비전과 Undo 항목 하나를 만들고 `EditReceipt`의 캐럿은 새 구역 첫 문단의 바이트 위치 0을 가리킨다. 오래된 리비전은 `StaleVersion`, 잘못된 UTF-8 경계는 `InvalidRange`, 지원하지 않는 문단 경계나 구역 구조는 `Unsupported`를 반환한다.

Windows GNU `native_section_break` 통합 테스트가 통과했다. 같은 구역에 있던 명시적 쪽 나누기를 새 구역으로 옮긴 뒤 HWP와 HWPX를 각각 재열어 기존 쪽 경계, 두 구역의 용지 설정 및 이어지는 쪽 조판을 확인했다. 실패 이후에는 저장 바이트와 비어 있던 Undo 이력이 유지됐고 Undo/Redo에서 양쪽 저장 상태가 복원됐다. 로그는 `build/rhwp-wrap/nr-13-editor-section-break.log`에 있다.

```powershell
cargo test --offline --locked -j 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-fast --test native_section_break
```

## Win32 메뉴 후보

편집 메뉴의 **구역 나누기**는 고유 명령 ID 1500으로 등록한다. 한글 조합이 끝난 상태에서 선택 영역이 없는 일반 본문 캐럿을 사용한다. 성공하면 새 구역의 첫 쪽으로 이동하고 기존 Win32 Undo/Redo를 사용한다.

표시와 포커스 이동 없이 만든 실제 Win32 창에서 편집 메뉴의 명령 ID를 조회하여 `WM_COMMAND`로 실행했다. HWP·HWPX 각각에서 문단 시작 요청 거절, 새 구역의 용지 설정과 캐럿, 기존 명시적 쪽 나누기와 인접 가로 용지 구역의 조판, 메뉴 Undo/Redo를 확인했다. 로그는 `build/rhwp-wrap/nr-13-win32-section-break.log`와 `build/rhwp-wrap/nr-13-win32-section-break-menu-regression.log`에 있다.

```powershell
cargo test --offline --locked -j 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-fast --bin jueony-editor-native hidden_win32_section_break_menu
```

01 기본 탭 후보와 공유하는 파일은 `document_menu.rs`, `preview.rs`, `window.rs`다. 기본 탭은 파일 메뉴와 설정 대화상자 경로를 사용하고 구역 나누기는 편집 메뉴와 본문 편집 경로를 사용한다. 통합 시 기존 암시적 번호가 유지되도록 명시적 ID 1500은 메뉴 열거형 끝에 둔다. 기존 쪽 나누기 명령은 별도 항목으로 유지한다.

문단 시작과 끝, 복합 개체·다단·세로쓰기 구역의 나누기, main 통합과 독립 한글 비교는 후속 범위다.
