# NR-13 · G057 양쪽 공통 한 줄 바탕쪽 위치

기준은 `1b357d40`이다. 기존 Win32 메뉴 **양쪽 공통 바탕쪽 문구…**(1518)는 현재 본문 구역에서 한 줄을 만들고 바꾸고 삭제할 수 있었다. 새 **양쪽 공통 바탕쪽 위치…**(1573)는 이미 있는 한 줄의 가로 값을 편집한다. 초기값은 저장된 위치다. 가로 위치는 기존 엔진의 왼쪽 문단 여백이며 HWPUNIT(1/7200인치) 단위로 용지 범위 안의 정수를 입력한다. 조사 중 세로 값은 두 형식에서 저장·재열기됐으나, HWP의 실제 렌더 트리에서는 기준선이 움직이지 않았다. 이 포트는 기존 세로 값을 보존한다. 문구 전체의 종이 영역 내 맞춤은 별도다.

버전이 있는 공개 계약 `section_master_position` / `set_section_master_position`은 가로 위치를 `PageLength`로 받는다. 기존 `section_master_text`에서 읽은 문구의 가로 위치 필드만 바꿔 다시 전달한다. 래퍼에서 공유 원본 자원과 이웃 구역 보존을 확인하며 새 위치에 필요한 서식은 기존 복제 경로를 사용한다. 대화상자 적용 전에 버전과 본문 캐럿을 재확인한다. 위치가 같으면 이력과 리비전이 유지되며 변경은 한 번에 Undo/Redo된다.

선택 범위는 현재 구역의 양쪽 공통 한 줄이다. 홀짝 전용, 여러 바탕쪽·여러 개체, 여러 줄 및 복합 레이아웃은 이 위치 포트의 편집 범위 밖이다. 글꼴·색·굵기 설정 메뉴는 추가하지 않았다.

고정 엔진 `1a76570e833917d15817415a53c09ad61ab3203f`, 준비 ID `51a97fdb577378f1`의 패치 254개를 대조했다. Rust 1.93.1 Windows GNU에서 준비된 의존성을 읽기 전용으로 재사용해 래퍼·편집기·테스트를 직접 빌드했다.

```powershell
cargo test --offline -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml shared_master_can_be_created_updated_and_deleted
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --test native_master_position
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests master_page_menu_edits_moves -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests win32_menu_ids_match -- --test-threads=1
```

Cargo 전체 회귀, 실사용자 프로필과 가시 데스크톱, 독립 한글 열기·인쇄는 미실행이다. Win32 범위는 격리 데스크톱이다.

## Windows 실측

| 실행 | 결과 |
| --- | --- |
| `wrapper-tests.exe shared_master_can_be_created_updated_and_deleted --test-threads=1` | 통과. 기존 양쪽 공통 텍스트 래퍼의 HWP/HWPX 추가·수정·삭제·재열기와 이웃 구역 렌더링. |
| `native_master_position.exe` | 통과. 두 형식의 가로 위치만 변경하고 세로 위치·사용자 지정 글자 크기·색·굵기와 이웃 구역을 보존했다. 범위 거절·무변경·구버전 거절 및 Undo/Redo 바이트를 대조했다. |
| `window-tests.exe master_page_menu_edits_moves --test-threads=1` | 통과. 격리 Win32에서 기존 추가·삭제와 위치 창 취소·용지 범위 거절·가로 이동·Undo/Redo를 수행했다. 양 형식 재열기의 가로 좌표, 고정된 기준선, 인접 구역 렌더링과 원본 파일 바이트를 확인했다. |
| `window-tests.exe win32_menu_ids_match --test-threads=1` | 통과. 메뉴 ID 고유성과 명령 매핑. |

검증 로그는 worktree의 `build/rhwp-wrap/g057/`에 있다.
