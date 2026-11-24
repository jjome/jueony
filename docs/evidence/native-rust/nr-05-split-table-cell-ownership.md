# NR-05 · NR-12 분할 표의 직접 셀 소유권

기준 main `f9c39e36`을 반영한 작업 브랜치의 로컬 기준은 `28f806fd`다. 같은 표가 여러 쪽에 걸쳐 나타날 때 전체 셀이 보이고 그 쪽에서 원본 셀을 확인할 수 있는 경우에만 직접 셀 편집 영역을 노출한다.

반복 제목행은 처음 그려진 원본 쪽에서 선택할 수 있다. 다음 쪽에 그려지는 복제 제목행은 클릭이나 F5 블록 확장의 새 편집 대상으로 인정하지 않는다. 쪽 중간에서 잘린 행 안의 셀 조각도 편집 영역에서 제외한다. 화면과 읽기용 표 구조에는 복제 제목행과 조각이 계속 나타난다. 다음 쪽에 전체가 그려지는 일반 본문 셀은 클릭, F5 선택, 편집에 계속 사용할 수 있다.

격리 Win32 시험 경로 1건이 통과했다. HWP·HWPX 입력에서 첫 쪽 제목행 선택, 다음 쪽 복제 제목행 클릭 및 F5 확장 거절, 마지막 본문 셀의 Win32 문자 입력을 확인했다. 실제 파일 저장·재열기 뒤 두 제목행과 원본 파일 바이트를 확인했다. 별도 래퍼 검사 4건은 두 형식의 절단 셀 좌표가 셀 또는 본문 편집 대상으로 해석되지 않는지와 기존 셀·표 배치를 확인했다. Win32 메뉴 및 정수·날짜 회귀 5건도 통과했다.

```powershell
cargo test --locked --offline --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/table-spans-qa --test cell_geometry --test table_pagination --test split_table_cell_geometry
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native --features native-isolated-desktop-tests -- --ignored split_table_repeated_headings_are_read_only_on_the_continuation_page
```

Windows GNU Rust 1.93.1의 캐시 검사 로그는 `build/rhwp-wrap/table-spans-cached/split-table-geometry-regression.log`, `win32_split_table_owner.log`, `win32_split_table_owner_desktop.log`다. 대상은 직접 표 셀이다. 중첩된 분할 표와 실제 한글 앱 비교는 후속 범위다.
