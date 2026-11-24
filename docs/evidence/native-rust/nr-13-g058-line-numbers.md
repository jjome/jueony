# NR-13 · G058 HWPX 기본 본문 줄 번호

고정 기준은 `b3d0c0a6`이다. Win32 파일 메뉴의 **본문 줄 번호 (HWPX)…**(1565)는 현재 본문 캐럿의 구역을 편집한다. 표시 여부, 쪽 또는 구역 재시작, 시작 번호, 표시 주기, 본문과의 거리를 입력한다. 시작 번호와 주기는 1–65535, 거리는 0–14173 HWPUNIT이며 왼쪽 여백보다 작아야 한다. 입력을 닫거나 취소하면 변경하지 않는다. 적용 시 캡처한 리비전과 구역을 다시 확인한다.

`SectionLineNumbers`와 `LineNumberRestart`는 버전이 있는 편집 진입점 `section_line_numbers` / `set_section_line_numbers`의 공개 계약이다. 실제 값은 엔진의 HWPX 구역 속성에 저장하며 공통 렌더 트리에 생긴 레이블을 일반 미리보기에서 그린다. 한 번의 변경은 Undo 한 건이고, 동일 설정은 리비전을 유지한다. HWP, 다단, 세로쓰기, 표·지원 외 개체, 구역 바탕쪽, 미지원 원본 번호 방식은 변경 전에 거절한다. 기존 원본의 미지원 설정을 변환하지 않는다. 실제 줄 번호 데이터가 있는 문서의 HWP 내보내기는 설정 손실을 막기 위해 거절한다. 번호 모드를 이어 매기는 기능과 한글 인쇄 대조는 범위 밖이다.

고정 엔진 커밋 `1a76570e833917d15817415a53c09ad61ab3203f`, 준비 ID `51a97fdb577378f1`의 패치 254개를 이름과 SHA-256으로 전부 대조했다. 변경한 래퍼와 편집기는 Rust 1.93.1 Windows GNU에서 기존 의존성 빌드를 재사용하여 직접 빌드했다. 전체 Cargo 테스트와 외부 한글 앱, 실사용자 프로필 및 가시 데스크톱은 미실행이다.

앱의 Cargo 매니페스트로 대상 검사를 재현할 수 있다. Win32 테스트에는 격리 데스크톱 생성 권한이 필요하다.

```powershell
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --test native_line_numbers
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --test native_page_setup_scope
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests native_line_number_menu -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests win32_menu_ids_match -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests all_section_page_setup_menu -- --test-threads=1
```

## 실측 결과

| Windows 실행 | 결과 |
| --- | --- |
| `native_line_numbers.exe` | 통과. 쪽 기준 7→7, 구역 기준 7→8 및 다음 구역 시작 3을 렌더 트리에서 확인했다. 레이블과 본문 baseline, 왼쪽 배치, 표시 주기, HWPX 재열기, Undo, 원본·이웃 용지 보존, HWP·다단·표·잘못된 값의 거절을 확인했다. |
| `native_page_setup_scope.exe` | 통과. 기존 HWP/HWPX 현재·전체 구역 용지 설정, 다단 거절, 파일 재열기 및 Undo/Redo. |
| `window-tests-final.exe native_line_number_menu --test-threads=1` | 통과. 격리 Win32 명령에서 취소, 잘못된 주기, 실제 적용, 새 HWPX 저장·재열기, Undo, 원본 파일 바이트를 확인했다. |
| `window-tests-final.exe win32_menu_ids_match --test-threads=1` | 통과. 기준 브랜치의 메뉴 ID 충돌 및 Win32 매핑 확인. |
| `window-tests-final.exe all_section_page_setup_menu --test-threads=1` | 통과. 기존 파일 메뉴의 HWP/HWPX 취소, 적용, 재열기, Undo. |

실측 로그는 worktree의 `build/rhwp-wrap/g058/`에 있는 `native_line_numbers-test.log`, `native_page_setup_scope-test.log`, `native_line_number_menu-final.log`, `win32_menu_ids_match-final.log`, `all_section_page_setup_menu-final.log`다.
