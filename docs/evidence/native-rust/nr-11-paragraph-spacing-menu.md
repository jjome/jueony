# NR-11 A030 문단 뒤 간격과 혼합 범위 서식

`편집 > 문단 뒤 6pt 간격`은 일반 본문 한 문단의 `spacing_after`만 1200(1/14400인치 단위)으로 설정한다. 현재 캐럿 또는 한 문단 선택을 사용한다. 선택과 기존 직접 서식은 유지되며 실제 변경은 한 번의 Undo로 돌아간다. 반복 적용은 리비전과 이력을 유지한다.

후속 문단이 있으면 저장된 줄 위치가 새 간격을 되돌리지 않도록 같은 페이지의 단일 단 일반 본문에서 후속 위치를 함께 옮긴다. 이 조건을 벗어나는 저장 줄 위치의 재계산은 별도 범위다.

## 소비자 계약

`184af208`의 메뉴에서 구역 합치기 `1508`, 문단 스타일 `1509`, 글꼴 슬롯 `1501`~`1507`을 유지했다. 첫 줄 들여쓰기는 `1510`이다. 07:09 통합 계약에서 `1511`은 다단에 배정됐으며 문단 뒤 간격은 `1512`로 조정했다. 간격과 들여쓰기는 같은 기존 문단 모양 API를 사용한다.

## 재현 명령

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/spacing-entry-target --features native-isolated-desktop-tests --bin jueony-editor-native body_spacing_moves
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/spacing-entry-target --features native-isolated-desktop-tests --bin jueony-editor-native mixed_body_range
```

기존 Windows GNU 캐시로 빌드하고 격리 데스크톱에서 `build/rhwp-wrap/spacing-entry-windows-tests.exe --nocapture --test-threads=1 body_spacing_moves mixed_body_range body_style font_menu first_line_indent_moves win32_menu_ids_match_only_genuine_menu_commands`를 실행했다. **8건 통과**.

- HWP·HWPX를 각각 HWND에 열고 실제 편집 메뉴 명령을 실행했다. 다음 문단의 기준선이 8px 내려갔고, 저장·재열기 후에도 같은 차이가 유지됐다. 한 번 Undo하면 이동이 되돌아갔으며, Redo로 복원했다. 혼합 밑줄 선택, 다음 문단의 서식과 입력 파일은 유지됐다.
- 별도 HWND 검사에서 `한📝`에 굵게를 적용했다. 선택 밖은 기존 굵기를 유지했고, 선택 안에서도 이모지에만 있던 밑줄과 문단 스타일 연결이 유지됐다. 두 형식의 저장·재열기와 한 번의 Undo를 확인했다.
- 기존 글꼴·스타일 팝업과 첫 줄 들여쓰기, 메뉴 ID 회귀도 같은 합본에서 통과했다.
