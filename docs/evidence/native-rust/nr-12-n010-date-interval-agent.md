# NR-12 N010 Agent 날짜 간격 채우기

기준 커밋은 `9d45bd18debd7819efbfe957b88541b46c39702d`이다. 메뉴 1841에서 F5로 고른 일반 본문 표의 연속 한 행 또는 열에 하루 또는 1년 간격으로 날짜를 채운다. 한 쪽·평면 표, 최대 24개 대상 셀이라는 기존 1824의 승인 경계를 재사용한다. 메뉴 1824의 한 달 간격 및 하이픈 표기 계약을 유지한다.

간격은 로컬에서 입력한다. 편집 확인에는 간격, 기준 셀, 변경 전후 셀 주소와 값이 표시된다. 모델에 보내는 고정 요청과 `fill_interval_dates`의 단일 슬롯 0에는 간격·날짜·주소가 없다. 전송 동의와 편집 승인은 별개다. 모달 뒤 대상 선택과 업무를 확인하고, 기존 전송 직전·결과 수신·승인 대기 적용의 업무·탭·선택·파일·보호·TSF 경계를 재사용한다. 승인 적용 전에 같은 형식의 사본을 저장하고 재열어 예상한 값과 배치를 확인한다.

허용 표기는 정확한 `YYYY-MM-DD`와 `YYYY.MM.DD`이다. 값은 기준 셀의 표기를 유지하며 기존 순수 달력 연산이 윤일·연말을 처리한다. 시간대·시각·DST 연산은 사용하지 않는다. 오른쪽에서 왼쪽으로 선택하면 다음 날짜가 왼쪽 셀들에 채워진다. 지원 밖 표기와 유효 달력 범위를 벗어난 결과는 거절한다.

## 재현

동일한 준비 엔진 `2d33cc40da36477e` 256패치와 검증된 오프라인 GNU Rust 1.93.1·LLVM-MinGW 환경을 사용한다. 다음 명령은 저장소 루트에서 실행한다.

```powershell
cargo test --release --locked --offline -j 1 --config profile.release.opt-level=0 `
    --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu `
    --target-dir build/n010/target --features native-isolated-desktop-tests,model-loopback-tests `
    --bin jueony-editor-native --no-run
```

폐기용 APPDATA·LOCALAPPDATA·TEMP를 설정 후, 출력에 표시된 테스트 exe에 다음 필터를 각각 `--test-threads=1 --nocapture`로 실행한다. 앞의 세 WinHTTP 필터는 `--ignored`도 사용한다.

- `native_openai_n010_date_interval_fill_uses_a_local_plan`
- `native_openai_n010_month_fill_menu_uses_a_local_plan`
- `native_openai_n010_formula_fill_preserves_the_local_plan`
- `date_fill_menu_flow`
- `native_date_fill_rejections_preserve_files_and_table_history_in_both_formats`
- `win32_menu_ids_match_only_genuine_menu_commands`

## 검증 결과

최종 오프라인 표적 빌드와 시험 실행이 종료 코드 0으로 끝났다. 링크 시작 시 가용 메모리는 4,580 MiB였다. 격리 Win32 메뉴 1841에서 HWP 25개, HWPX 25개 시나리오가 통과했다. 점 표기 정방향의 하루 간격은 2024.02.28 → 2024.02.29 → 2024.03.01, 1년 간격은 2024.02.29 → 2025.02.28 → 2026.02.28을 확인했다. 두 간격 모두 하이픈 표기와 오른쪽에서 왼쪽으로의 역방향 선택을 확인했다. 정상 8개 사본에서 기준·대상·이웃 셀, 저장 재열기, 단일 Undo/Redo와 원본 바이트를 대조했다.

잘못된 간격·날짜와 취소는 전송 전에 거절했다. 루프백 요청 본문과 도구 스키마를 검사했고, 위조·중복 응답, 늦은 업무·탭·선택·동일 바이트 원본 교체·보호·TSF 대기 또는 잠금에서 편집을 적용하지 않았다. 같은 바이너리에서 메뉴 1824의 40개 월 채우기 시나리오, 1837의 42개 수식 시나리오, 수동 날짜 및 메뉴 ID 회귀를 포함해 Rust 표적 7건이 통과했다.

초기 검수의 1824 비공개 값 단언이 고정 지시의 “한 달”을 세션 값으로 잘못 간주했다. 1841에만 사용자가 선택한 간격의 비전송을 단언하도록 시험을 고치고 전부 재실행했다. 새 간격을 실제 HWND에서 저장한 사례는 가로 선택이다. 1841 세로 방향, 정규 설치 키트, 전체 Cargo, 실제 제공자 호출은 미실행이다.

원본 로그는 이 작업트리의 build/n010에 있다. 최종 시험 바이너리 SHA-256은 8aa6de50a043e28ce38fa6742e82c17297980d8d5023303c0e749cd5ff519e70이다.

| 원본 로그 | SHA-256 |
| --- | --- |
| date-interval-binary.log | ad9daaada5dd67cf99b26d02cd48dbd18f18f298ae42dbbb50465876cf22b4d6 |
| date-interval-build.log | e20c66374950e1a22d679af85bca453e7119a6f27ff306656726c732581a061b |
| date-interval-date_fill_menu_flow.log | 82b06a6fff9126b2fea41a582368b33aca621a303cd4e03c6cf021a2ae29a716 |
| date-interval-memory.log | 4c91bb174d30331dabc48bf2d1430e637669b334a52b363b75fd7d1d85df40d6 |
| date-interval-native_date_fill_rejections_preserve_files_and_table_history_in_both_formats.log | 3ec53366fd6c9d9c995bd4b78963c66e84c9e67899769d69d360b8acef3703bc |
| date-interval-native_openai_n010_date_interval_fill_uses_a_local_plan.log | 4c1fe97532252a8d6f1ea1221bac1de85915f96eb6b3cb0ae6231d415b350416 |
| date-interval-native_openai_n010_formula_fill_preserves_the_local_plan.log | 44729f589607eee2ba6aab747ced06f5dd9304e2fc23a36ef0a7f0de7f145a63 |
| date-interval-native_openai_n010_month_fill_menu_uses_a_local_plan.log | c50bff61258f4c014e80207b285ea9eac77842922d8efe56d0d9c1dd362259ea |
| date-interval-win32_menu_ids_match_only_genuine_menu_commands.log | 5e8771c3bb1ee6ee540ed782f3be944719eac8378917b15ebbe158d0cdfaf357 |
