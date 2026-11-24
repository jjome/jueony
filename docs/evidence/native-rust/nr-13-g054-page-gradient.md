# NR-13 · G054 두 색 쪽 그러데이션

기준 커밋은 `5f6299c3`이다. Win32 파일 메뉴의 구역·홀수·짝수 **두 색 그러데이션**(1575–1577)은 본문 캐럿의 현재 구역을 대상으로 한다. 서로 다른 두 색을 `#RRGGBB`, 각도를 0–360 정수로 받는다. 구역 메뉴는 양쪽 기본 슬롯과 기존 홀짝 슬롯을 함께 바꾼다. 홀짝 메뉴는 선택된 슬롯의 채움만 변경한다. 첫 쪽 표시 정책과 채움 영역은 원래 구역 설정을 따른다.

기존 `set_agent_page_background_native`의 명령과 자원 검증을 재사용한다. `section_page_gradient` / `set_section_page_gradient`의 값은 `PageGradient`다. 구역 조회는 양쪽 기본 슬롯 값을 반환한다. 홀짝 슬롯과 그림·복합 소스는 엔진 토큰으로 검증한다. 테두리·채움 범위·공유 원본 자원과 다른 구역은 보존한다. 편집 기록은 변경당 한 건이며 동일한 적용은 리비전을 유지한다. 새 공유 자원은 복제 경로를 사용한다. 렌더 트리의 색 정지점과 축을 Direct2D 브러시에 그대로 전달한다.

그림, 원형 및 고급 그러데이션, 사용자 정지점, 혼합·투명 채움 등 엔진이 읽기 전용으로 다루는 소스는 해당 슬롯을 수정하기 전에 거절한다. 기존 단색 메뉴는 단색·없음 편집 계약을 유지하므로 두 색을 단색 또는 없음으로 직접 바꾸는 경로는 제공하지 않는다. 새 첫 쪽 전용 범위 지정이나 여러 구역 일괄 변경은 이 포트의 범위 밖이다.

고정 엔진 `1a76570e833917d15817415a53c09ad61ab3203f`, 준비 ID `51a97fdb577378f1`의 패치 254개 이름과 SHA-256을 대조했다. Rust 1.93.1 Windows GNU에서 래퍼·편집기·테스트를 직접 `rustc`로 다시 빌드했다. 의존성은 격리된 기존 빌드에서 읽기 전용으로 재사용했다.

| Windows 실행 | 결과 |
| --- | --- |
| `domain-tests.exe` | 통과. HWP/HWPX RGB와 방향·렌더 정지점, 구역/홀짝, 잘못된 각도/같은 색, Undo/Redo 바이트와 인접 구역. |
| `wrapper-tests.exe gradient_rejects_radial --test-threads=1` | 통과. 두 형식에서 원형·내장 PNG 배경의 전체·표적 홀수 편집 거절, 거절 후 바이트 및 반대쪽 독립 적용. |
| `wrapper-tests.exe gradient_preserves_first_page --test-threads=1` | 통과. 두 형식에서 첫 쪽과 테두리 영역, 렌더 트리와 SVG 색. |
| `wrapper-tests.exe parity_background_round_trip --test-threads=1` | 통과. 기존 홀짝 단색 회귀. |
| `wrapper-tests.exe rendered_border_obeys_scope --test-threads=1` | 통과. 기존 테두리 포함 및 표시 회귀. |
| `window-tests.exe native_two_color_background_menu --test-threads=1` | 통과. 격리 Win32 메뉴 취소·입력 거절·홀짝·Direct2D 다시 그리기, 양 형식 저장·재열기·Undo·원본 보호. |
| `window-tests.exe win32_menu_ids_match --test-threads=1` | 통과. 등록 명령 ID 및 매핑 대조. |

로그는 worktree의 `build/rhwp-wrap/g054/`에 있다. 대상 Cargo 검사는 아래 명령으로 재현할 수 있다. Win32 테스트에는 격리 데스크톱 생성 권한이 필요하다.

```powershell
cargo test --offline -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml gradient_
cargo test --offline -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml parity_background_round_trip
cargo test --offline -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml rendered_border_obeys_scope
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --test native_page_gradient
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests native_two_color_background_menu -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests win32_menu_ids_match -- --test-threads=1
```

전체 Cargo 회귀, 실사용자 데스크톱·프로필, 독립 한글 열기·인쇄 대조는 미실행이다.
