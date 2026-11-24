# NR-13 · G054 두 색 배경을 단색 또는 없음으로 바꾸기

기준 `0ea44572`. 현재 본문 캐럿의 구역에서 기존 **구역·홀수·짝수 두 색 그러데이션** 메뉴를 연 뒤 `단색 #RRGGBB` 또는 `없음`을 명시하면 해당 범위의 지원되는 두 색 선형 채움을 교체한다. 기존 두 색 입력은 계속 지원한다. 접두어가 없는 한 색 입력이나 빈 입력은 거절한다. 취소하면 변경이 없다.

공개 버전 포트는 `replace_section_page_gradient`다. 구역 범위에서는 기본 슬롯과 기존 홀짝 슬롯을 검사한 뒤 그러데이션 슬롯만 바꾼다. 홀짝 범위에서는 선택된 슬롯만 바꾼다. 이미 있는 단색·없음은 유지한다. 대상에 그림·원형·복합 채움이 있으면 엔진 사전 검사에서 일괄 거절한다. 기존 단색 명령과 매크로는 종전 보호를 계속 사용한다. 추가 메뉴 ID는 없다.

원본 하위 정의와 자원을 복제하고 채움 참조만 바꾼다. 테두리, 첫 쪽 표시, 머리말·꼬리말 포함, 구역과 이웃 페이지는 유지한다. 실제 변경은 Undo 한 건이다.

## Windows 실측

Rust 1.93.1 Windows GNU에서 준비된 의존성을 읽기 전용으로 재사용해 대상 소스를 직접 `rustc`로 다시 빌드했다. worktree의 `build/rhwp-wrap/g054-revert/`에 로그가 있다.

- `domain-tests.exe` 통과. HWP/HWPX 홀수 단색, 나머지 그러데이션 지우기, 기존 단색 유지, 렌더·재열기·Undo 바이트, 인접 구역·일반 단색·매크로 거절.
- `wrapper-tests.exe`의 `gradient_rejects_radial`, `gradient_preserves_first_page`, `parity_background_round_trip`, `rendered_border_obeys_scope` 통과. 양형식 그림·원형 거절, 반대쪽 독립, 첫 쪽·테두리 영역·머리말/꼬리말 플래그, 기존 단색·테두리.
- `window-tests.exe`의 `native_two_color_background_menu`, `win32_menu_ids_match` 통과. 격리 실제 메뉴 취소·명시 입력·Direct2D·저장 재열기·Undo·원본 보호.

```powershell
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --test native_page_gradient
cargo test --offline -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml gradient_
cargo test --offline -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml parity_background_round_trip
cargo test --offline -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml rendered_border_obeys_scope
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests native_two_color_background_menu -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests win32_menu_ids_match -- --test-threads=1
```

전체 Cargo 회귀, 실사용자 데스크톱·프로필, 독립 한글 열기·인쇄는 미실행이다.
