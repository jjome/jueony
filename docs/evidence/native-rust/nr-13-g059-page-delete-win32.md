# NR-13 · G059 완결 일반 본문 쪽 삭제 Win32 연결

기준 `3e351ad4`. 기존 편집 포트 `93f2581f`를 `01c9e6ec`로 독립 이관했다. 편집 메뉴 **현재 본문 쪽 삭제…**(1620)는 표시 중인 쪽과 선택 없는 본문 캐럿의 실제 쪽·완결 문단 주소가 일치할 때만 확인창을 연다. 한 구역의 명시적으로 나눈 완결 일반 본문 가운데 쪽만 대상으로 한다. 확인창은 1부터 센 쪽 번호와 삭제할 문단 전체를 보여 주며 기본 버튼은 아니요다. Windows 확인창에서 전체 문단을 보일 수 있도록 512 UTF-16 단위를 넘으면 이 메뉴를 거절한다.

확인창은 기존 파일 명령 가드를 사용해 일반 탭 전환을 막는다. 승인 직후 활성 탭, 표시 쪽, 선택과 본문 캐럿을 확인하고 버전형 편집 포트에서 편집기·문서 리비전·쪽·본문 지문을 다시 확인한다. 이후 승인된 문단만 삭제하며 남은 쪽 조판과 자원이 달라지면 변경하지 않는다. 빈 구역 삭제와 별도 명령이다.

Rust 1.93.1 Windows GNU에서 준비 의존성을 읽기 전용으로 사용해 대상 소스를 직접 빌드했다. 테스트에는 합성 HWP/HWPX와 격리 Win32 데스크톱을 사용했다. 테스트 로그는 `build/rhwp-wrap/g059-win32/`에 있다.

```powershell
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --test native_body_page_removal
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests native_body_page_menu -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests win32_menu_ids_match -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests native_empty_section_menu -- --test-threads=1
```

전체 Cargo 회귀, 실사용자 데스크톱·프로필, 독립 한글 열기·인쇄 장치는 미실행이다.

## Windows 실측

- `domain-tests.exe` 1건 통과. HWP/HWPX 쪽·편집기·리비전 승인 재사용과 보호 범위, 이웃, 재열기 및 Undo/Redo.
- `window-tests-final.exe native_body_page_menu --test-threads=1` 1건 통과. 두 형식에서 표시 쪽과 캐럿 불일치, 확인 취소, 확인창 중 탭 전환 차단, 표시 쪽 이동과 별도 편집 이후 오래된 승인 거절, 단색 원본 거절을 확인했다. 승인 성공은 한 쪽만 줄고 양옆 조판과 원본 파일이 보존되며 한 번 Undo로 원래 인코딩 바이트를 복원했다.
- `window-tests-final.exe win32_menu_ids_match` 및 `native_empty_section_menu` 각 1건 통과.
