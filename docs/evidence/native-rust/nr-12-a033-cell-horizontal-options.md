# NR-12 A033 단순 셀 가로 정렬 선택

기준 `85707b84f8acbbec3191767a29a525a18e026818`. 기존 1816을 사용하며 왼쪽·가운데·오른쪽 중 한 값을 로컬에서 확정한다. 모달 전에 선택 셀을 캡처하고 닫힌 직후 같은 셀·탭·리비전과 잠금을 확인한 뒤 정확한 현재/제안 정렬을 준비한다. N045에서 고정 지시와 슬롯 0만 보내고 새 편집 승인에서 같은 셀·파일 지문·잠금을 다시 검사한다.

같은 한 쪽·2×2·비병합·단일 문단·단일 글자 모양 경계를 사용한다. rhwp-wrap은 기존 ParaShape 요청 매핑의 왼쪽·가운데·오른쪽 값만 허용하고 같은 구조·리소스 계획 검사를 사용한다. 기존 `cell_centered`와 `center_cell_paragraph` 공개 호출을 그대로 유지한다.

## 별개 가능성

세로 정렬은 기존 엔진 `set_cell_properties_native`의 `verticalAlign`에 별도 좁은 포트를 만들 후보가 있다. 한 셀 속성만 달라지는지, 표 세로 위치·행 높이·쪽·인접 셀 및 동형식 리소스·Undo를 별도 입증해야 한다. 이 후보에는 그 경로를 연결하지 않았다. 열 너비·행 높이는 기존 양형식 안전 포트, 독립 안 여백은 기존 HWPX 안전 포트를 사용한다. HWP 안 여백 보호를 유지했고 배경색·글자색·글자 크기는 별도 리소스·조판 검증 범위다.

## 실행 근거

Windows GNU Rust 1.93.1, 오프라인 직접 `rustc`를 사용했다. 256패치 준비 엔진 `b6aa318a7e40efc6`의 매니페스트 SHA256은 `ca6654888fff9d65314e87eddf42142c606d0b4a19554b7027b9d87d5822833a`다. 현재 소스의 래퍼 및 에디터 RLIB를 새로 만들고, 현재 에디터 `main.rs`를 `--test --cfg feature="native-isolated-desktop-tests" --cfg feature="model-loopback-tests"`로 타입 검사·링크했다. 출력 경로는 이 작업트리의 무시 디렉터리 `build/rhwp-wrap/a033-cell-bold`다.

| 해당 디렉터리의 재현 명령 | 결과 | 원시 로그 SHA256 |
| --- | --- | --- |
| `options-wrapper.exe a033_single_cell_alignment_round_trip --nocapture --test-threads=1` | 1 통과. HWP/HWPX 세 값, 치수·여백·이웃 보존, 지원 범위 밖 요청의 바이트 보존 | `9f3bba4b50d21ef05cd49989e2c1175855c8f383a8b56afd929c54ff7daa329f` |
| `window.exe native_openai_a033_cell_alignment_release_menu --nocapture --test-threads=1` | 격리 HWND·로컬 loopback 1 통과. 양형식 세 값의 동형식 재열기·격자/여백/문자열·원본/단일 Undo, 양형식 적용 취소, HWPX 전송 거절·오래된 셀/탭·인자 주입 거절 | `48b6b96724f4c9f292f549a3549626c5d91f41b5236f14ff3c0866bf01d0576f` |
| `window.exe a033_cell_alignment_rejects_late_lock_and_source_replacement --nocapture --test-threads=1` | 1 통과. HWP/HWPX 늦은 잠금, 바이트가 같은 다른 원본 파일, Undo 없음 | `8af47afc2e67156a993ddf0521d0d254d19a00c976a7e473823976f38227bcbf` |
| `window.exe win32_menu_ids_match_only_genuine_menu_commands --nocapture --test-threads=1` | 1 통과. 기존 1816 매핑과 중복 검사 | `20f99d3e5bed0898dad6155f80959918d335a321386c7eeb1279279010c4df0e` |

전체 릴리스 설치, 실제 외부 공급자, 독립 한글 앱과 세로 정렬은 미실행.
