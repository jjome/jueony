# NR-11 A039 선택한 본문 문단에 저장 스타일 적용

## 소비자 계약

- `Jueony::paragraph_style_declarations(version)`는 버전을 확인하고 문서에 저장된 문단 스타일의 ID와 표시 이름을 반환한다. 문자 스타일, 주소 범위를 넘는 ID, 문단·글자 모양 참조가 없는 정의는 목록에서 제외한다. 같은 이름은 문서 내부 ID로 구분한다.
- `Preview::capture_body_style_selection()`는 한 일반 본문 문단 안의 비어 있지 않은 선택을 캡처한다. 소비자는 `current`를 현재 ID로, `declarations`를 선택 항목으로 사용한다.
- 목록에서 선택한 ID를 같은 Preview의 `apply_body_style_selection(captured, style_id)`에 전달한다. 다른 Preview 또는 오래된 문서 버전은 `StaleVersion`, 달라진 선택 범위나 목록에 없는 ID는 `InvalidRange`다.
- 적용 단위는 선택이 속한 문단 전체다. 선택한 글자만의 직접 서식을 변경하는 명령과 적용 범위가 다르다. 적용 시 캐럿·선택 앵커를 유지하고, 한 편집으로 기록한다. 현재 스타일을 다시 고르면 편집 이력과 버전이 유지된다.

래퍼는 기존 스타일 적용 경로를 사용해 스타일 연결을 갱신한다. 문단의 직접 모양과 각 글자 구간의 직접 서식은 유지하고, 스타일에 연결된 글자 모양은 대상 스타일을 따른다. 대상이나 원래 스타일의 모양 참조가 없으면 거절한다.

## af6a8b3a 기준 Win32 진입점

`편집 > 문단 스타일 적용`의 고정 명령 ID는 `1508`이다. 04의 구역 나누기 ID `1500`, 글꼴 슬롯 `1501`~`1507`, 최근 문서 `1600`~`1609`와 겹치지 않는다. `3c4c4b83`의 메뉴 트리와 01·04 후보를 확인했다.

명령은 현재 Preview의 본문 범위, 문서 리비전, 선언 목록을 캡처한 뒤 글꼴 메뉴와 같은 Win32 팝업에 스타일 이름과 ID를 표시한다. 닫기 또는 취소는 편집을 남기지 않는다. 문서 리비전과 선택을 다시 검증한 후 적용한다. 첫 아홉 항목은 숫자 접근 키로 선택할 수 있다.

## 검사 명령

```powershell
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --target-dir build/rhwp-wrap/style-selection-target --lib paragraph_alignment
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/style-selection-target --bin jueony-editor-native body_style_selection
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/style-selection-target --features native-isolated-desktop-tests --bin jueony-editor-native body_style_menu
```

준비된 Windows GNU 도구와 기존 고정 엔진 캐시를 사용했다. `build/rhwp-wrap/style-selection-wrapper-tests.exe paragraph_alignment --nocapture` **7건 통과**. 잘못된 글자 모양 ID를 주입한 스타일은 목록에서 제외됐으며, 직접 적용도 거절했다. 문단과 문서 리소스가 유지됐다.

`build/rhwp-wrap/style-selection-windows-tests.exe body_style_selection --nocapture` **1건 통과**. Windows Preview에서 `앞한📝끝`의 `한📝`을 선택해 저장된 `본문` 스타일을 적용했다. 캐럿과 선택 앵커, 직접 가운데 정렬, 이모지에만 적용된 밑줄이 유지됐다. 두 형식 모두 저장·재열기 뒤 같은 스타일 ID와 직접 서식을 확인했다. 이전 버전, 달라진 선택, 잘못된 ID를 거절했고 동일 값과 Undo/Redo도 확인했다.

메뉴 연결 뒤 `build/rhwp-wrap/style-entry-wrapper-tests.exe paragraph_alignment --nocapture` **7건 통과**. 격리된 데스크톱에서 `build/rhwp-wrap/style-entry-windows-tests.exe --nocapture --test-threads=1 body_style font_menu win32_menu_ids_match_only_genuine_menu_commands` **5건 통과**. 실제 `WM_COMMAND`로 팝업을 열어 닫았을 때 리비전과 TSF 선택이 유지됐다. 팝업 타이머에서 선택만 이동시킨 후 접근 키로 스타일을 고르면 편집이 거절됐다. 정상 선택에서는 캐럿 방향과 선택 범위가 유지되고 리비전이 한 번 증가했다. 편집 전후 및 Win32 Undo/Redo 직후 HWP와 HWPX를 각각 저장·재열기해 스타일 연결, 직접 가운데 정렬과 이모지 밑줄을 확인했다. 입력 파일 바이트도 유지됐다.

## 07:09 현재 스타일 표시와 형식 전환

통합 명령은 구역 합치기 `1508`, 문단 스타일 `1509`, 첫 줄 들여쓰기 `1510`, 다단 `1511`, 문단 뒤 간격 `1512`다. 기존 글꼴 슬롯 `1501`~`1507`은 유지된다.

격리 데스크톱에서 `build/rhwp-wrap/style-view-win32-tests.exe --nocapture --test-threads=1 body_style font_menu native_paragraph_tab_dialog native_section_default_tab_dialog body_spacing_moves win32_menu_ids_match_only_genuine_menu_commands` **9건 통과**. Win32 메뉴에서 현재 스타일 한 항목만 체크됐다. HWP 입력의 스타일을 메뉴에서 바꾸고 HWPX를 다른 경로에 저장해 실제 HWND에서 다시 열었다. 그 HWND에서 선택을 복원했을 때 현재 스타일 ID와 밑줄 친 보조 평면 문자의 렌더링 폭을 확인했다. HWP와 HWPX 저장본 각각에서 변경 전후의 해당 글자 폭은 0.1px 이내로 같았다. 취소와 달라진 선택, 글꼴·문단 탭·구역 기본 탭 회귀도 통과했다.
