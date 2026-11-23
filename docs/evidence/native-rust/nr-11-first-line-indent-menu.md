# NR-11 A030 첫 줄 들여쓰기 Win32 후보

`편집 > 첫 줄 10pt 들여쓰기`는 일반 본문 한 문단을 대상으로 첫 줄 들여쓰기를 10pt로 설정한다. 현재 캐럿 또는 같은 문단의 선택을 사용한다. `Jueony::paragraph_geometry`로 현재 문단 모양을 읽고 `Jueony::set_paragraph_geometry`로 첫 줄 값만 바꾼다. 저장 단위는 1/14400인치이며 10pt는 2000이다. 같은 값을 적용하면 버전과 이력을 유지한다.

## 통합 기준 소비자 검사

`c3b4fa7f`에는 글꼴 진입점이 들어 있다. 차기 01 후보 `3eb5ecfe`의 메뉴 계약은 구역 합치기 `1508`, 문단 스타일 `1509`, 기존 글꼴 슬롯 `1501`~`1507`이다. 후보의 메뉴 소스와 고정 ID 수신 검사를 `build/rhwp-wrap/next-main-menu-consumer.exe --nocapture`로 빌드·실행해 2건 통과했다.

들여쓰기의 별도 후보 ID는 차기 01 후보에서 비어 있는 `1510`이다. 소비자 변경은 편집 메뉴 등록과 Window 명령 전달, Preview의 기존 문단 모양 호출이다. 통합 기준에는 01이 배정한 스타일 ID `1509`를 사용한다.

## 재현 명령

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/indent-entry-target --features native-isolated-desktop-tests --bin jueony-editor-native first_line_indent_moves
```

격리 데스크톱에서 `build/rhwp-wrap/first-line-indent-tests.exe --nocapture --test-threads=1 first_line_indent_moves win32_menu_ids_match_only_genuine_menu_commands` **2건 통과**. 실제 Win32 명령으로 HWP와 HWPX를 각각 열고 `한📝`을 선택한 상태에서 적용했다. 첫 줄의 캐럿과 첫 렌더링 구간이 약 13.3px 오른쪽으로 이동했다. 혼합 밑줄 선택의 범위와 방향이 유지됐으며, 같은 값 재적용은 리비전을 유지했다. Undo/Redo에서 위치가 왕복했고 저장·재열기 후 첫 줄 값, 좌우 여백과 문단 간격, 왼쪽 정렬, 이모지에만 적용된 밑줄, 입력 파일 바이트를 확인했다.
