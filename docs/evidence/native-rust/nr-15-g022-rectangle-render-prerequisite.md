# NR-15 G022 직속 사각형 화면 렌더 선행 조건

기준은 `b138a0c8fc4fdd13d5e6006afb83105830055cc4`다. 준비 엔진 `51a97fdb577378f1`의 `layout/shape_layout.rs`에서 사각형 노드에 쪽 경계와 구역·문단·컨트롤 인덱스를 배치한다. 이 정보는 엔진 렌더 트리 안에 있다.

`engine/rhwp-wrap/src/rhwp.rs`의 `collect_preview`는 사각형을 만나면 글상자만 `PageTextBox`로 투영한다. `apps/editor-native/src/render.rs`의 Win32 `draw_once`가 그리는 문서 개체는 그림, 표 경계, 수식 등이며 독립 사각형의 획이나 채우기를 그리는 경로는 없다. 따라서 현재 HWND에서 보이는 사각형을 검증된 주소에 연결한다는 조건을 충족할 수 없다. 기존 클릭과 `P`는 그대로 유지했다.

재착수 조건은 직속 사각형에 대해 Win32 그리기와 히트 테스트가 같은 검증된 쪽 경계와 본문 주소를 사용하게 되는 것이다. 그때 단일·비회전·가시 도형으로 범위를 좁혀 겹침과 그룹을 제외할 수 있다. 이번 검증에는 독립 사각형 자체의 HWND 위치·선택·모달·취소가 포함되지 않는다.

## 검증

`git diff --exit-code 77f9fcdf..b138a0c8 -- apps/editor-native engine/rhwp-wrap engine/patches`가 통과해 두 기준의 해당 소스 및 테스트가 동일함을 확인했다. 기존 Windows 하니스를 같은 worktree에서 격리 데스크톱으로 다시 실행했다.

```powershell
$source = 'build/rhwp-wrap/nr15-shape-0ea'
& "$source/wrapper-tests.exe" --test-threads=1 --nocapture edits_only_the_addressed_text_box_in_both_formats
& "$source/harness.exe" --include-ignored --test-threads=1 --nocapture native_selected_textbox_modal native_equation_inspector native_selected_png_resize_modal native_selected_png_placement_modal
git diff --check
```

래퍼 1건과 격리 Win32 4건이 통과했다. 양형식의 독립 사각형과 그룹 주소는 글상자 읽기·편집 포트에서 거절되고 인코딩 바이트가 유지됐다. 실제 HWND에서는 그룹 안 글상자의 `P` 거절, 직속 글상자 모달의 취소·포커스·원본 보존, 기존 PNG와 수식 모달을 확인했다.

| 로그 | SHA-256 |
| --- | --- |
| `build/rhwp-wrap/nr15-rectangle-b138/wrapper.log` | `fb7f170b18d9883aa5de923e8ddcbe699cd23377d5af0707f4cabc099559d281` |
| `build/rhwp-wrap/nr15-rectangle-b138/win32.log` | `424f419a50b048104abbac2ca52ae6893f58e380b9f20ee84ba5f1431395c2af` |
