# NR-13 · G056 구역 용지 적용 범위

기준 커밋은 `86798a66`이다. 파일 메뉴의 기존 **용지 설정**은 현재 구역에 적용한다. 새 **전체 구역 용지 설정...**(1530)은 현재 구역을 초기값으로 표시하고 확정한 용지 크기·방향·일곱 여백을 한 번에 적용한다. 기존 현재 구역 매핑은 계속 캐럿을 사용하며 표 셀에서는 앵커 구역을 사용한다. 창이 열린 동안 대상 리비전과 활성 구역이 바뀌면 거절한다. 번호를 입력해 임의의 구역이나 여러 구역을 선택하는 기능은 이 범위에 포함되지 않는다.

래퍼의 `set_all_section_page_setup`는 문서 순서로 변경 대상만 준비한다. 기존 단일 구역 검증 규칙을 재사용한다. 변경 대상에 다단·세로쓰기·복합 콘텐츠·재구성 불가능한 원본 스트림이 있으면 변경 전에 거절한다. 이미 같은 설정인 구역은 건너뛴다. 각 적용 직후 구역 모델과 나머지 구역·리소스를 확인하며 중간 오류는 전체 배치를 되돌린다. 실제 변경은 편집 이력 한 항목이며 같은 값은 리비전과 이력을 유지한다. 용지 설정 경로와 파일 메뉴만 확장하며 인쇄 모드나 설정을 갱신하지 않는다.

## Windows 검증

고정 rhwp 준비 소스 `1a76570e833917d15817415a53c09ad61ab3203f`와 준비 ID `51a97fdb577378f1`의 패치 매니페스트를 대조했다. Rust 1.93.1 Windows GNU에서 변경한 래퍼와 편집기 및 테스트를 다시 빌드했다. 아래 실측은 기존 빌드의 의존성을 읽기 전용으로 재사용한 직접 `rustc` 빌드의 결과다. 새 Cargo 타깃 전체 빌드는 중단했다.

| 실행한 테스트 명령 | 결과 |
| --- | --- |
| `domain-tests.exe` | 1건 통과. HWP/HWPX 각각 현재·전체 적용, 내용과 구역 순서, 표적 용지와 여백, 구버전 거절, 동일 설정, Undo/Redo, 다단 포함 변경 거절 시 원본 바이트 유지 |
| `window-tests.exe all_section_page_setup_menu --test-threads=1` | 1건 통과. 격리 Win32 파일 메뉴, 취소 시 리비전 유지, 실제 모달 적용, HWP/HWPX 파일 재열기, 두 구역 용지·본문·Undo 및 원본 파일 보호 |
| `window-tests.exe win32_menu_ids_match --test-threads=1` | 1건 통과. 등록 ID 및 Win32 명령 매핑 |
| `git diff --check` | 통과 |

worktree 내 로그는 `build/rhwp-wrap/g056/`의 `domain-test.log`, `window-test.log`, `menu-test.log`다. Cargo에서는 앱 매니페스트를 기준으로 다음 테스트를 재현할 수 있다. 격리 Win32 테스트는 데스크톱 생성 권한이 필요하다.

```powershell
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --test native_page_setup_scope
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests all_section_page_setup_menu -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests win32_menu_ids_match -- --test-threads=1
```

실사용자 프로필과 가시 데스크톱, 외부 편집기, 인쇄 장치, Cargo 전체 회귀는 미실행이다.
