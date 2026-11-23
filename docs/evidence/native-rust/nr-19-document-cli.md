# NR-19 Windows 문서 검사 및 PDF CLI 검증

2026-11-23 · Windows x64 GNU · 고정 rhwp 엔진

`jueony-doc inspect`는 파일 형식과 쪽 수를 JSON으로 반환하며, 요청한 쪽의 치수와 표·셀 수를 조회한다. `export-pdf`는 문서 전체 또는 1부터 센 연속 쪽을 새 파일로 내보낸다. 기존 편집기 실행은 기본 Cargo 대상에서 계속 작동한다. [실행 형식](../../../apps/editor-native/.dosa/bin/jueony-doc.md)

Windows 검사 3개에서 두 형식과 WinRT PDF 재열기, 선택 쪽 및 전체 쪽 수, 잘못된 인수와 경로, 기존 출력과 원본을 유지하는 동작을 확인했다. 빌드한 CLI를 별도 프로세스로 실행해 한국어 상대 경로의 HWP·HWPX 3쪽을 검사하고 각 파일에서 1쪽 PDF를 생성했다. 두 입력과 이전 출력 바이트는 유지됐다.

| 로그 | SHA-256 |
| --- | --- |
| `test.log` | `fce6ed86adce34ee55d809cae431fe00c24097e78d5774455173c160b12c5092` |
| `smoke.log` | `25baac56e440e3ed2b884f7eb29c83e3c2e212c729eef8631bf87d79c2007bd0` |

로그 위치는 `build/rhwp-wrap/doc-cli-probe`다. 모아찍기, 기관 문서 세부 검사와 MCP는 후속 범위다.

## 2026-11-24 쪽 배치 검사 명령

Windows x64 릴리스 CLI에서 한글·공백·이모지 경로의 실제 HWP·HWPX를 `audit <문서> 1-2`로 두 번씩 읽었다. 두 형식 모두 2쪽의 동일한 빈 관측 목록과 제한 미도달 플래그를 돌려줬다. 범위 오류는 종료 코드 2, 손상된 문서는 1이었다. 기존 `inspect`와 선택 쪽 `export-pdf`도 실행해 열린 원본과 기존 PDF의 SHA-256이 유지되는지 확인했다. PDF 렌더러는 검수 PC에서 D2Coding 대체 글꼴을 찾지 못했다는 경고를 기록했다.

릴리스 `--bin jueony-doc` 테스트는 5개가 통과했다. 실제 HWP·HWPX 취급과 원본 바이트 유지 외에도 합성 관측의 표 주소, 겹치는 두 번째 셀, 그림의 비유한 좌표를 JSON `null`로 표시하는 규칙, 오래된 버전과 범위 거절을 확인했다. [CLI 결과 계약](../../../apps/editor-native/.dosa/bin/jueony-doc.md)

| `build/rhwp-wrap/doc-cli-audit-qa` 로그 | SHA-256 |
| --- | --- |
| `test.log` | `ea47a3fcfdafba2963c9a3c41bfac0897330f2f6cdc8617ce4499b2374d2573b` |
| `build.log` | `9a31a2e27a9298856728bee36f17126ba641dc517434afcd4417734fd380c822` |
| `smoke.log` | `b9cf9709407f1cb70bd6bcb22594c988ef8e3cc5e0e54e83bf463ed6f60a5e46` |
