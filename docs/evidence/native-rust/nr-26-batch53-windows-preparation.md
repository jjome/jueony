# NR-26 53차 Windows 검수 준비

로컬 제품 `e6d65697b3df4047edf9c368bb1bca2e08ed49ce` 위에 `a644d1b5`의 지정 후보 `0285cbfbb a8c3cc7b7 0687c533e 9baae128f bb2414e02 69d1b6492 b0b7027d1 0bfb48a7a 6c06f1dca 847ecb149 f97697345 91f1a7b05 ca8a9db18 a09c3ec3b 93a05b123 b561e6f0c`만 순서대로 적용했다. 충돌 없이 16개 stable patch ID가 모두 일치했다.

동결 소스 `52dec7025a0aaa220033bba6be1041b0cd957b73`, 트리 `3fa02086ce1d2e4f5586c18dba67d5978f0e1844`, 아카이브 SHA-256 `0F81E177445F5688FC6CCB6A3138D8B8A28EBA6D8B4FD85C99A91429A88E47A6`. 원시 준비 경로 `build/nr26/batch53`.

`shared-files.patch`로 제품 기준의 `window.rs`, `window_tabs_test.rs`, `window_body_style.rs`를 대조했다. 일반 Ctrl+Enter 메시지 가로채기와 쪽 나누기 핸들러가 유지됐다. G091은 글상자 캐럿이 활성일 때 별도 F2·문자·다시 그리기 경로를 처리한다. 기존 그림 단일/쌍 입력 및 포커스 검사도 유지했다. 스타일 파일에서는 G038 두 리프와 시료 선택을 추가했고 N013 갤러리 경로는 유지했다. `window_tabs_test.rs`와 업무 팝업 파일에는 기준 대비 변경이 없었다.

## 슬롯 인계 후 실행

Windows GNU, 공식 257패치 `ccf528d99a449241`, 잠긴 오프라인 캐시, 단일 잡. 일반·격리 전체 타입, 래퍼 생성기, 단일 격리 앱 링크와 정확 앱 18건, 공식 래퍼 정확 9건을 순차 실행한다. 각 EXE의 `--list`에서 모듈 포함 정확 이름을 확인한다.

| 범위 | 실행할 표적과 대조 |
| --- | --- |
| G038 두 리프 | `rhwp::nested_cell::tests::g038_export_two_nested_leaves_order_fixtures --exact --include-ignored`를 별도 빈 `JUEONY_G038_TWO_NESTED_LEAVES_FIXTURES`에서 실행한다. 정상·보호 HWP/HWPX 네 읽기 전용 시료의 전후 SHA-256을 기록한다. 앱 `g038_native_two_nested_leaves_style_order_hwp`·`_hwpx`, 래퍼 `g038_two_nested_leaves_style_order_hwp`·`_hwpx`, 검증된 기존 한 리프 양형식 앱·래퍼를 포함한다. |
| G091 글상자 | `g091_drawn_rectangle_story_run_utf16_caret_roundtrip`에서 양형식 실제 F2 한 글자, 다시 그리기·늦은 보호·저장/재열기·Undo와 일반 본문 보존을 검사한다. 범위·복구 앱과 소유 geometry 래퍼, N021 Ctrl+Enter·일반 표 메뉴·B079 캡션을 대조한다. |
| G113·G099 | HWP 대표 글꼴 메뉴의 셀 거절과 기존 대표 글꼴 앱·파일 대조, 혼합 각주 부모 exact와 기존 방향 선택 대조를 실행한다. G099 자식은 부모가 제공한 폐기 루트에서만 검수한다. |
| N009·기존 창 대조 | `rhwp::table_formula_fill::stored_sum_probe::n009_hwp_sum_exact_same_width_candidate`는 `--include-ignored`로 실행하고 기존 witness와 구분한다. HWP 제품 저장 SUM 지원이 추가됐다는 근거로 쓰지 않는다. N013 갤러리, N015 그림 쌍과 N023 업무 팝업을 앱에서 별도 대조한다. |

기존 시료 56개 지문을 재대조했다. 이전 성공·실패 로그, a43 ZIP·영수증 포함 보존 목록 4,073개의 SHA-256은 `724361872ECBCEA3E92C07C5DAD463E645C2EF6067223AC710DF727BD964898B`다. 소스 선언 28개, PowerShell 구문 및 `git diff --check`를 확인했다. 슬롯 인계 전이므로 Cargo, 링크, 바이너리 등록 검사, 새 시료 생성 및 HWND는 미실행이다.
