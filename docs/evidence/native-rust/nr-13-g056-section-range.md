# NR-13 · G056 선택 구역 범위의 용지 설정

기준은 `05d11836`이다. 파일 메뉴 **선택 구역 범위 용지 설정…**(1587)에서 문서 순서 기준의 첫 구역과 끝 구역을 쉼표로 구분해 입력한다. 번호는 1부터 시작하고 끝 구역을 포함한다. 두 끝점이 실제 문서에 있는지 같은 문서 리비전에서 조회한다. 다음 용지 설정 창 제목에 검증된 범위를 표시하며 초기값은 범위의 첫 구역 설정이다. 활성 구역과 리비전은 두 단계에서 확인하며 어느 창에서 취소해도 변경하지 않는다.

공개 편집 계약 `set_section_range_page_setup`는 0부터 시작하고 끝을 제외하는 연속 `Range<usize>`를 받는다. 빈 범위, 역순, 범위 밖은 거절한다. 기존 현재·전체와 같은 원자 적용을 사용한다. 변경할 구역이 다단·바탕쪽을 포함하거나 안전한 원본 재구성이 불가능하면 전체 범위를 변경 전에 거절한다. 이미 요청값과 같은 구역에는 쓰지 않는다. 실제 변경은 Undo 한 번으로 복원된다. 선택한 구역이 아닌 양쪽 이웃의 용지·본문·조판을 보존한다. 불연속 구역 선택은 이 범위에 포함되지 않는다.

인쇄 드라이버 설정과 인쇄 범위는 기존 인쇄 경로가 처리한다. 문서의 구역 용지 변경을 인쇄 설정 작업으로 전달하지 않는다.

고정 엔진 `1a76570e833917d15817415a53c09ad61ab3203f`, 준비 ID `51a97fdb577378f1`의 패치 254개와 SHA-256을 대조했다. Windows GNU에서 Rust 1.93.1로 대상 소스와 테스트를 직접 다시 빌드했다. 기존 준비 의존성을 읽기 전용으로 재사용했다.

```powershell
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --test native_page_setup_scope
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests selected_section_range_menu -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests all_section_page_setup_menu -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests win32_menu_ids_match -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests print_dialog::tests -- --test-threads=1
```

Cargo 전체 회귀, 실사용자 프로필·가시 데스크톱, 실물 인쇄 장치 및 외부 한글 열기는 미실행이다. Win32 테스트는 격리 데스크톱에서 실행한다.

## Windows 실측

| 실행 | 결과 |
| --- | --- |
| `domain-tests.exe` | 2건 통과. HWP/HWPX 가운데 두 구역의 용지 크기·방향·여백, 양쪽 이웃 조판·본문, 범위와 구버전 거절, 다단·바탕쪽 포함 시 원자 거절과 바이트 보존, Undo/Redo. |
| `window-tests-final.exe selected_section_range_menu --test-threads=1` | 1건 통과. 두 대화상자의 취소, 역순·범위 밖 거절, 선택한 첫 구역의 초기값, 두 형식 저장·재열기, Undo 및 원본 바이트. |
| `window-tests-final.exe all_section_page_setup_menu --test-threads=1` | 1건 통과. 기존 전체 구역 Win32 동작. |
| `window-tests-final.exe win32_menu_ids_match --test-threads=1` | 1건 통과. 메뉴 ID 및 Win32 매핑. |
| `window-tests.exe print_dialog::tests --test-threads=1` | 8건 통과. 인쇄 페이지 범위, 드라이버 모드 복제 및 개인 영역, 인쇄 순서, 취소·오류 처리. 최종 빌드에서도 범위와 드라이버 관련 4건을 다시 통과. |

로그는 worktree의 `build/rhwp-wrap/g056-range/`에 있다.
