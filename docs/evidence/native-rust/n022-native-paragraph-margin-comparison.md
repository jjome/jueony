# N022 네이티브 문단 여백 복합키 비교 입력

기준 `4aa5ec852bf71b413365c82cd7752783603e024d`. 정규 Win32 메시지는 `window.rs`에서 `measure_shortcut`과 본문 서식 대상 보호를 거친다. 좌우 여백의 한 단계는 200 저장 단위(1pt)다. 셀 포커스나 셀 보기 상태에서는 일반 본문 조절 포트가 편집을 거절한다.

| 네이티브 키 | 현재 동작 |
| --- | --- |
| Ctrl+F7 / Ctrl+F8 | 양쪽 −1pt / +1pt |
| Ctrl+Alt+F5 / F6 | 왼쪽 −1pt / +1pt |
| Ctrl+Alt+F7 / F8 | 오른쪽 +1pt / −1pt |
| Ctrl+Shift+G / D / F | 왼쪽 +1pt / 오른쪽 +1pt / 오른쪽 −1pt |
| Ctrl+F5 / F6, Ctrl+Shift+I | 첫 줄 −1pt / +1pt, +1pt |

기존 N022 WebView 근거는 Ctrl+F7 증가와 Ctrl+F8 감소를 기록한다. 네이티브의 방향은 G021에서 검증한 계약을 유지했다. 한글 2024를 실행할 수 없어 물리 키 전달, 표 셀에서의 동작, 두 환경의 차이는 확인하지 않았다.

## 재현

Windows GNU Rust 1.93.1, 동일 래퍼와 공식 255패치 엔진 `14adbbf83c779371`의 기존 오프라인 캐시를 사용한다. 앱 라이브러리와 Win32 하니스만 순차 링크한다. 시험 데스크톱 권한 및 폐기용 TEMP·TMP·APPDATA·LOCALAPPDATA가 필요하다.

```powershell
& ./build/n022-paragraph-margin/build-targeted.ps1
& ./build/n022-paragraph-margin/harness.exe g021_paragraph_measure_keys_roundtrip --nocapture --test-threads=1
& ./build/n022-paragraph-margin/harness.exe n022_margin_chords_preserve_table_cell_and_body --nocapture --test-threads=1
```

고정 입력은 첫 문단 `한🙂글`, 다음 문단 `옆 원문`, 초기 여백·첫 줄 0, 문단 뒤 간격 800 단위다. 각 형식의 재열기 뒤 첫 문단 UTF-8 바이트 0의 0기준 쪽 번호, 문단 스타일 ID, 페이지 좌표계의 캐럿 x·y와 좌우 여백·첫 줄 저장값을 기록한다. 표 검사는 별도 입력의 다음 문단에 삽입한 2×2 표의 첫 셀을 실제 창에서 클릭하고, 키 후 포커스·버전·Undo, 사본 재열기와 원본 바이트를 대조한다.

Win32 표적 2건 통과. HWP·HWPX 모두 첫 문단의 쪽 번호는 0, 스타일 ID는 0이다.

| 저장·재열기 단계 | 왼쪽·오른쪽·첫 줄 저장 단위 | 캐럿 x·y |
| --- | --- | --- |
| 초기 | 0 / 0 / 0 | 113.400 / 132.900 |
| 적용 | 400 / 200 / 200 | 117.400 / 132.900 |
| Undo | 600 / 400 / 200 | 118.700 / 132.900 |
| Redo | 400 / 200 / 200 | 117.400 / 132.900 |

표 셀 포커스에서 네 조합을 보내도 두 형식의 버전, 셀 캐럿, Undo 상태와 원본 바이트가 유지됐다. 재열기에서 본문 여백과 스타일 ID, 표 주소도 일치했다. 로그는 `build/n022-paragraph-margin/body.log`, `table.log`, `build.log`에 있다. 최초 표적 빌드 전 여유 물리 메모리는 3,849,792 KiB였다.

## Ctrl+Shift+E의 파일 명령 우선순위

기준 `8ffb019a2ff98758034efda1f6038fed2a8eec55`. [기록된 조합](../../38-paragraph-selection-state-result.md)은 왼쪽 여백 감소의 두 입력으로 Ctrl+Alt+F5와 Ctrl+Shift+E를 열거한다. 현재 네이티브에서 Ctrl+Shift+E는 PDF 내보내기이고, Ctrl+Alt+F5의 왼쪽 여백 감소는 1pt다. 네이티브에 이미 배정된 파일 명령을 보존하고 두 경로를 실제 메시지 처리에서 대조한다.

HWP·HWPX의 역방향 본문 선택에서 Ctrl+Shift+E가 실제 PDF 선택기를 열고, 취소 후 PDF·편집 이력이 생기지 않으며 선택과 문서 리비전이 유지되는지 검사한다. 파일 모달 가드가 걸린 동안 Ctrl+Alt+F5로 편집할 수 없어야 한다. 가드를 풀면 같은 키가 왼쪽 여백만 1pt 줄이고 선택을 유지하며, 같은 형식의 사본 재열기와 한 번의 Undo로 값과 원본 바이트를 대조한다.

```powershell
& $isolatedExe --exact window::window_paragraph_measure::tests::n022_pdf_shortcut_keeps_priority_over_left_margin_alias --include-ignored --test-threads=1 --nocapture
```

제품 키 매핑은 그대로다. 이번 표적은 `git diff --cached --check`까지 수행했다. 새 Win32 실행, 물리 입력 및 독립 한글 2024 비교는 미실행이다.

## 162차 연속 본문 문단의 여백 변경

같은 구역의 연속 일반 본문에서 세 문단 이상을 선택하면 왼쪽·오른쪽·양쪽 여백 단축키가 전체 범위에 적용된다. 각 키 조합은 한 번의 편집과 한 번의 Undo로 처리한다. 실제 Win32 HWP·HWPX에서 역방향 선택과 주변 문단, 가시 캐럿, 문단별 설정값, 동형식 재열기와 원본 바이트를 대조했다. 라이브러리의 마지막 대상 오류는 앞에서 시도한 변경까지 원복했다.

정규 263에서 라이브러리 1건과 교정 앱 2건이 통과했다. 첫 앱 빌드는 시험 콜백 캡처에서 중단돼 테스트 주소의 생성 위치를 워커 안으로 옮긴 뒤 실행했다. 통합 파일 다섯 개를 시험 소스와 대조했고, 그중 호스트·편집 포트·미리보기 세 파일에는 먼저 검증한 G099 네 문단 각주가 함께 들어 있다.

앱 EXE SHA-256 `7317a419614d18e5926f9bf72184bae21d3961bac078ffef422cec5ab587c308`, 라이브러리 결과 SHA-256 `2cff6f7bf7b518f3528aaab6d2d710c4a21fac55aa0bc3362c0852e212b05e45`, 앱 결과 SHA-256 `c2d78c1d3e1bada2a1978b0f78464a3099b0a1391ec1d5b3bf871835d1587f0a`. 원시 `build/nr26/preserved-batch162-n022-n017`.
