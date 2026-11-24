# NR-12 G051·G052 한 쪽 HWPX 표 사각형 병합과 표 경계 보호

기준은 `b4ba077f`다. 기존 F5와 표 병합·분할 메뉴를 사용한다. 한 쪽에 3×3 본문 표, 구분 본문, 1×2 본문 표를 생성하고 두 표 모두 두 글자 셀을 채운다. 같은 격리 Win32 데스크톱과 임시 프로필에서 편집과 재열기를 수행한다.

- F5와 오른쪽·아래 방향키로 네 셀 선택 표시를 확인한다. 기존 병합 시작 셀과 끝 셀을 오른쪽 아래에서 왼쪽 위 순서로 지정하고, 병합된 사각형의 너비와 높이를 원래 네 셀의 외곽과 각각 대조한다. 바로 이웃 셀 및 다른 표의 사각형과 텍스트를 확인한다.
- 다른 표의 셀을 끝으로 선택하거나, 셀 편집 후 Undo로 버전이 바뀌거나, 이미 병합된 셀을 새 사각형에 포함할 경우 메뉴가 비활성화된다. 직접 명령을 보내도 문서 버전이 바뀌지 않는다.
- 정상 병합은 한 번의 Undo와 Redo로 전환한다. HWPX 사본에서 병합 내용의 순서, 이웃 셀과 다른 표의 내용, 구분 본문 및 재열기 병합 사각형을 검사한다. 분할 사본은 원래 격자와 다른 표 텍스트를 대조한다. 최초 HWPX 파일의 바이트를 비교한다.
- 래퍼에서는 엔진이 정상 병합한 직후 같은 구역의 다른 표에 `XY → XZ`를 강제로 적용한다. 길이가 같아도 보존 검사가 편집을 거절하며, 같은 문서에서 HWP와 HWPX 각각 편집 직전의 직렬화 바이트를 복원한다. 정상 재시도는 성공하며 다른 표는 `XY`를 유지한다.

병합 상태에서 사각형과 모든 바깥 셀의 위치·크기가 일치했다. 분할하면 병합으로 모인 문단이 왼쪽 위 셀에 남으므로 표시 행 높이는 재배치된다. 세 행의 실측은 병합 전 66.67/66.67/106.67 DIP, 분할 후 90.76/74.62/74.62 DIP였다. 분할 검사는 셀 주소와 열 너비, 별도 표의 위치·크기·본문, 분할 직후와 재열기의 표시 사각형을 대조한다. 초기 실측은 `win32-split-reflow.log`에 있다.

## Windows 재현

Rust 1.93.1 Windows GNU 및 준비 엔진 `51a97fdb577378f1`을 사용한다. 엔진 기준 커밋과 254개 패치의 SHA-256이 준비 매니페스트와 일치한다. 오프라인 캐시를 읽어 래퍼·앱 테스트 실행 파일을 만들고 출력 및 임시 프로필은 이 worktree에 둔다. Win32 테스트는 비활성 데스크톱을 만드는 권한이 필요하다.

```powershell
$qa = 'build/rhwp-wrap/g051-g052'
& "$qa/editor.exe" native_hwpx_rectangle_merge native_table_span_menus native_nested_caret nested_horizontal_span_menus native_hwpx_table_size_axes win32_menu_ids_match --include-ignored --test-threads=1 --nocapture
& "$qa/wrapper.exe" rectangle_merge_rolls_back --test-threads=1 --nocapture
```

Cargo로 같은 시험을 재현할 때는 두 명령 모두 `--locked --offline --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g051-g052/cargo`를 사용한다. 앱은 `cargo test --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests` 뒤에 위 Win32 필터와 옵션을 `--`로 넘긴다. 래퍼는 `cargo test --manifest-path engine/rhwp-wrap/Cargo.toml --lib` 뒤에 `-- rectangle_merge_rolls_back`를 넘긴다. 이 세션의 실제 실행은 위의 캐시 기반 테스트 바이너리를 사용했다.

최종 격리 Win32 **6건 통과**, 래퍼 **1건 통과**, 실패 0건. 로그는 같은 경로의 `prepared.log`, `build.log`, `relink.log`, `win32.log`, `wrapper-build.log`, `wrapper.log`다. 새 2×2 사각형의 Win32 저장 검사는 HWPX에 한정했다. 기존 단순 병합·분할과 중첩 한 행의 Win32 회귀는 두 형식을 사용한다. 독립 한컴 한글, 물리 입력, 전체 Cargo와 일반 릴리스는 실행하지 않았다.
