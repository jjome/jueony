# NR-13 · G053 현재 구역 쪽 테두리 정책

기준 커밋은 `9d255e6e`다. Win32 파일 메뉴 **현재 구역 쪽 테두리 범위…**(1567)는 본문 캐럿이 속한 구역을 대상으로 한다. 테두리 표시를 모두, 구역 첫 쪽만, 구역 첫 쪽 제외 중에서 지정한다. 양쪽 기본 슬롯, 홀수 슬롯, 짝수 슬롯의 머리말과 꼬리말 포함을 각각 설정한다. 첫 쪽 표시 정책은 구역 공통이며 홀짝 슬롯별로 따로 저장하는 포트는 없다. 대화상자의 대상 구역과 리비전은 적용 전에 재검사한다.

`section_page_border_policy` / `set_section_page_border_policy`는 `SectionPageBorderPolicy`를 사용한다. 쪽 기준 테두리만 포함값 변경을 허용한다. 종이 기준 테두리는 기존 포함값을 유지하며 표시 범위를 바꿀 수 있다. 기존 테두리 선·간격·기준, 채움 표시값, 하위 BorderFill과 자산, 이웃 구역·본문·용지·줄 번호를 보존한다. 홀짝 슬롯이 없을 때는 양쪽 기본값을 상속하며 서로 다른 포함값을 지정할 때만 해당 슬롯을 구성한다. 변경은 이력 한 건이고 동등한 정책은 리비전을 유지한다.

일반 가로쓰기 한 단과 단순 배경을 지원한다. 그림·그러데이션 등의 배경, 다단, 바탕쪽, 특수 제어 및 안전하게 재구성할 수 없는 원본은 편집 범위 밖이다. 번호로 지정한 임의 구역, 전체 문서 적용, 새 구역 생성, 새 선 생성, 선 스타일·위치 기준 편집은 이 Win32 포트에서 제공하지 않는다.

고정 엔진 `1a76570e833917d15817415a53c09ad61ab3203f`와 준비 ID `51a97fdb577378f1`의 패치 254개 이름과 SHA-256을 대조했다. Rust 1.93.1 Windows GNU의 직접 `rustc` 빌드로 변경 래퍼·편집기·테스트를 다시 빌드했으며 기존 고정 의존성 빌드를 읽기 전용으로 재사용했다.

```powershell
cargo test --offline -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml rendered_border_obeys_scope
cargo test --offline -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml parity_background_round_trip
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --test native_page_border_policy
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --test native_line_numbers
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests native_page_border_policy_menu -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests win32_menu_ids_match -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests native_line_number_menu -- --test-threads=1
```

Cargo 전체 회귀, 실사용자 프로필·가시 데스크톱, 독립 한글 열기 및 인쇄는 미실행이다.

## 실측

| 실행 | 결과 |
| --- | --- |
| `wrapper-tests.exe rendered_border_obeys_scope --test-threads=1` | 통과. HWP/HWPX의 실제 홀짝 테두리선 위·아래 좌표, 첫 쪽만/첫 쪽 제외의 재열기 렌더링, 하위 자원 불변, 종이 기준 포함 변경 거절과 바이트 유지. |
| `wrapper-tests.exe parity_background_round_trip --test-threads=1` | 통과. 기존 홀짝 배경 및 체크포인트. |
| `native_page_border_policy.exe` | 통과. 두 형식의 정책 재열기, 홀짝 배경, 구역·본문 배치, HWPX 줄 번호, Undo/Redo, 동등 설정 및 구버전 거절. |
| `native_line_numbers.exe` | 통과. HWPX 저장 및 렌더링 회귀. |
| `window-tests.exe native_page_border_policy_menu --test-threads=1` | 통과. 격리 Win32에서 두 형식의 메뉴 취소, 적용, 다른 파일 저장·재열기, Undo와 원본 바이트. |
| `window-tests.exe win32_menu_ids_match --test-threads=1` | 통과. 메뉴 ID 고유성과 명령 매핑. |
| `window-tests.exe native_line_number_menu --test-threads=1` | 통과. 격리 Win32 줄 번호 메뉴 회귀. |

Windows 실행 로그는 worktree의 `build/rhwp-wrap/g053/`에 있다.
