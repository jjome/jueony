# NR-12 G123 표·셀 크기와 오래된 적용 대상

기준은 `1b357d40f6641f724086f05b46c5e9993eddb055`이다. 이 기준의 WebView에는 G123 동작 기록이 있고, 네이티브 메뉴에는 표·셀 크기 명령이 없었다. 편집 메뉴의 **표·셀 크기 (열 너비·행 높이)…**에서 일반 본문 표의 셀 하나를 선택하고 너비와 높이를 mm로 입력한다. 선택 셀의 열 전체와 행 전체를 함께 조정하며 응답 한 건이 Undo 한 건이다. 읽기와 적용은 기존 표 구조 판정, 고정 엔진의 셀 크기 변경과 재조판, 편집 이력을 사용한다.

모달에는 문서 버전, 편집기 식별자, 열린 경로, 활성 탭, 쪽, 표 주소, 셀 블록 또는 캐럿과 텍스트 선택을 묶는다. 확인 뒤 어느 대상이 달라져도 엔진에 쓰기 전에 거절한다. mm는 기존 용지 설정과 같은 정수 환산을 사용하며, 소수 셋째 자리로 표시한 최초 HWPUNIT 값은 변환 후에도 그대로다. 취소와 같은 값 확인은 이력을 만들지 않는다.

직사각형 본문 격자를 지원한다. 병합·중첩·보호·반복 제목행, 복합 셀, 캡션, 인라인 표, 여러 셀 블록과 개별 셀의 독립 경계 이동은 범위 밖이다. Agent 연결과 독립 한컴 한글 비교는 별도다.

## Windows 재현

Rust 1.93.1 Windows GNU, 검증된 고정 엔진 준비 ID `51a97fdb577378f1`과 로컬 캐시를 사용한다. 테스트는 임시 HWP·HWPX, 별도 `LOCALAPPDATA`·`APPDATA`·`TEMP`와 격리 Win32 데스크톱을 사용한다. 아래 테스트는 실제 메뉴의 대화상자에 확인과 취소를 보내고, 모달이 열린 사이 테스트 콜백으로 선택·버전·편집기·탭을 바꾼다.

```powershell
cargo test --release --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- native_table_cell_size_modal native_date_fill_rejections native_table_pagination_menu native_table_fill_modals win32_menu_ids_match three_millimetre_decimals --include-ignored --test-threads=1 --nocapture
```

이번 빌드는 워크트리의 `build/rhwp-wrap/g123/build.ps1`로 래퍼와 앱을 직접 컴파일하고, Windows 테스트 바이너리 `editor.exe`에 같은 필터를 전달했다. 최종 테스트 소스는 `relink.ps1`로 다시 빌드했다. 최종 결과는 **6건 통과, 실패 0건**이다.

- HWP·HWPX에서 실제 모달의 취소·무변경 확인 후 원래 HWPUNIT와 이력 보존을 확인했다.
- 동일 버전의 다른 편집기, 같은 탭의 선택 또는 리비전 변경, 활성 탭 변경 후 승인을 각각 거절했다. 리비전을 바꾼 편집의 기존 Redo를 유지했다.
- 40 mm × 9 mm는 각각 11339 × 2551 HWPUNIT로 저장됐다. Undo 한 번으로 원래 크기가 복구됐고, Redo 후 두 형식의 별도 사본을 재열어 해당 열과 행, 다른 축의 크기, 네 셀의 본문과 원본 파일 바이트를 대조했다.
- 날짜 및 정수 채우기, 제목행·쪽 나눔, 메뉴 ID, mm 환산 회귀가 통과했다. 이 후보의 전체 Cargo와 일반 릴리스 빌드는 미실행이다.

로그는 `build/rhwp-wrap/g123`의 `build.log`, `relink.log`, `win32.log`에 있다.
