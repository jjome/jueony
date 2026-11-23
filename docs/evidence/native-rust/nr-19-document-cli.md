# NR-19 Windows 문서 검사 및 PDF CLI 검증

2026-11-23 · Windows x64 GNU · 고정 rhwp 엔진

`jueony-doc inspect`는 파일 형식과 쪽 수를 JSON으로 반환하며, 요청한 쪽의 치수와 표·셀 수를 조회한다. `export-pdf`는 문서 전체 또는 1부터 센 연속 쪽을 새 파일로 내보낸다. 기존 편집기 실행은 기본 Cargo 대상에서 계속 작동한다. [실행 형식](../../../apps/editor-native/.dosa/bin/jueony-doc.md)

Windows 검사 3개에서 두 형식과 WinRT PDF 재열기, 선택 쪽 및 전체 쪽 수, 잘못된 인수와 경로, 기존 출력과 원본을 유지하는 동작을 확인했다. 빌드한 CLI를 별도 프로세스로 실행해 한국어 상대 경로의 HWP·HWPX 3쪽을 검사하고 각 파일에서 1쪽 PDF를 생성했다. 두 입력과 이전 출력 바이트는 유지됐다.

| 로그 | SHA-256 |
| --- | --- |
| `test.log` | `fce6ed86adce34ee55d809cae431fe00c24097e78d5774455173c160b12c5092` |
| `smoke.log` | `25baac56e440e3ed2b884f7eb29c83e3c2e212c729eef8631bf87d79c2007bd0` |

로그 위치는 `build/rhwp-wrap/doc-cli-probe`다. 모아찍기, 기관 문서 세부 검사와 MCP는 후속 범위다.
