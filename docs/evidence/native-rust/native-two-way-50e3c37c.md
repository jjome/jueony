# Windows 통합 검증 · 50e3c37c

기준은 `50e3c37c`다. 검증한 제품 소스는 `b7b97f672518e3cfb3cda28b083ec1e46aaa22cb`다.

| 범위 | 입력 | 적용 |
| --- | --- | --- |
| NR-12 A037/A038 한 쪽 단순 표 행·열 삭제 | `77529660` | `d2cd30e6` |
| NR-10 G114 인라인 PNG 잘라내기 보호 | `71607932` | `b7b97f67` |

## 격리 Win32

같은 빌드에서 **24건 통과, 실패 0건**. HWP·HWPX의 실제 편집 창에서 표의 가운데 행·열을 각각 삭제하고 남은 셀의 치수·내용·캐럿, 원본, 단일 Undo/Redo와 저장 사본을 대조했다. 병합·중첩·제목행, 마지막 행·열, F5 다중 선택은 문서·격자·Undo를 유지한 채 거절됐다. 열 및 행 균등, 제목행·쪽 나눔, 단순·사각형·중첩 병합과 메뉴 ID도 검사했다.

합성 Ctrl+X에서 지원되는 말단 인라인 PNG는 게시 성공이 확인된 뒤에만 삭제됐다. 잠김, 게시 미확인, 문단 중간 그림과 중복 요청에서 그림·선택·문서 버전·원본을 검사했다. 성공 후 남은 그림과 Unicode 본문을 HWP·HWPX로 재열고, Undo가 직전 직렬화 바이트를 복원하는지 확인했다. 로컬 HGLOBAL 시험은 같은 핸들·바이트를 확인하고 대체 핸들·변경 데이터·짧은 버퍼를 거절했다. 기존 그림 크기·배치와 합성 HTML·텍스트 붙여넣기도 통과했다.

Windows GNU Rust 1.93.1, LLVM-MinGW 및 준비 엔진 `51a97fdb577378f1`을 사용했다. 패치 SHA-256 254개는 매니페스트와 일치했다. 실행 파일과 폐기 프로필, 로그는 `build/rhwp-wrap/integrate-2209`에 있다.

```powershell
$qa = 'build/rhwp-wrap/integrate-2209'
& "$qa/editor.exe" native_inline_png_cut native_selected_png_resize_modal native_selected_png_placement_modal 'clipboard::tests::' html_clipboard native_paste_rejection_preserves native_delete_table_strips native_hwpx_rectangle_merge native_hwpx_equal_rows native_hwpx_equal_columns native_table_span_menus nested_horizontal_span_menus native_nested_caret window_table_pagination win32_menu_ids_match --include-ignored --test-threads=1 --nocapture
cargo build --bins --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/native-six/cargo-target
```

격리 테스트 바이너리는 `native-isolated-desktop-tests,model-loopback-tests`를 사용했다. `win32.log` SHA-256은 `3faad52f476cdc5a105dc7a4f307335f95a2eb97baed386de70d2e1b2f99a9a3`다.

일반 Windows 릴리스는 종료 0으로 편집기·문서 CLI·업무 CLI를 생성했다. `release.log` SHA-256은 `73395342376dc0c1b6d8a7e3fc3d40b84f1d4515d63f36597be2675b5072e5db`다.

## 01 후속 병합 영향

`150aba6b`는 이 후보에 적용하지 않았다. 공통 조상 `f0f2950c1cbffe652095bbeb2b9023d706b98864`에서 `git merge-tree`로 전체 이력을 대조했을 때 충돌 표시는 `document_menu.rs`에만 있었다. 기존 시험용 책갈피와 출시용 책갈피 1599의 ID·테스트 목록, 표 삭제 1751·1752를 함께 조정해야 한다. 세 ID 값은 서로 다르다. 편집 계약, 어댑터, Host, Jueony, Preview, Window 및 래퍼 진입점도 두 이력에서 변경됐다. 사전 병합은 해당 지점에 텍스트 충돌을 보고하지 않았으며, 병합 이후 양형식·메뉴·책갈피 회귀는 아직 실행하지 않았다. 원본 분석은 `merge-analysis.log`에 있다.

전체 Cargo는 이번 독립 후보에서 실행하지 않았다. 실제 사용자 클립보드와 OS 클립보드 게시·타 앱 붙여넣기, 물리 입력·IME, 독립 한컴 한글도 미실행이다.
