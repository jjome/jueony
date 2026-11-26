# NR-09 휴대용 키트 73쪽 CLI 교차 계측

기존 [키트 및 입력 지문](nr-09-4bde1a73-f514be8b-open-preflight.md)을 그대로 사용했다. 이 세션의 Windows Known Folder는 폐기 경로 형식이었고 기존 Jueony 데이터와 기관 정책 환경 변수가 없었다. 관측마다 새로운 Known Folder를 받을 수 있는 실행 환경은 제공되지 않아 GUI를 시작하지 않았다. 정규 앱의 Known Folder는 APPDATA 변수만 바꿔 분리할 수 없다.

Windows x64 10.0.26200.0, 논리 프로세서 12개, 물리 메모리 13,682,638,848바이트. 2026-11-27 00:57:43 KST에 호스트 프로세스 조회에서 Cargo·Rust·링커·네이티브 편집기가 없음을 확인하고 시작했다. 각 표본 직전·직후의 같은 경쟁 프로세스 검사도 통과했다. 시작 시 가용 메모리 관측 범위는 3,169,828,864–4,238,503,936바이트다. 짧은 비관측 구간의 외부 부하까지 배제할 수는 없다.

각 표본은 새 CLI 프로세스와 별도 폐기 TEMP/TMP·APPDATA·LOCALAPPDATA를 사용했다. 프로세스 시작 직전부터 종료가 관측될 때까지의 벽시계 시간이다. 두 형식 각각 제품 순서를 교대한 6쌍, 전체 24건이 종료 0과 정확한 73쪽 stdout으로 통과했다. 매번 입력 SHA-256을 확인했고 두 실행기 지문도 전후 동일했다. OS 캐시는 비우지 않았으므로 첫 쌍은 초기 관측으로 분리했다.

| 형식 | 제품 | 초기 ms | 후속 n | 후속 중앙값 ms | 후속 최소–최대 ms |
| --- | --- | ---: | ---: | ---: | ---: |
| HWP | f514be8b | 8493.169 | 5 | 67.552 | 61.428–82.982 |
| HWP | 4bde1a73 | 1723.261 | 5 | 66.156 | 59.239–81.293 |
| HWPX | f514be8b | 74.008 | 5 | 62.091 | 59.163–88.763 |
| HWPX | 4bde1a73 | 69.617 | 5 | 68.246 | 57.136–77.686 |

초기 HWP 두 표본은 후속과 규모가 달랐고 원인은 계측하지 않았다. 후속 구간도 두 제품의 범위가 겹친다. 이 표는 제품 CLI의 열기·페이지 수 집계 경로다. GUI 시작, 문서 HWND, 첫 페인트 및 GUI 프로세스 메모리는 미측정이다. 두 제품 사이 앱과 엔진 변경이 함께 있으므로 257번째 패치의 단독 효과는 판정할 수 없다.

~~~powershell
& docs/evidence/native-rust/nr-09-portable-cli-inspect-73.ps1 -FixtureDirectory 'C:/Users/jjome/.codex/worktrees/79ef/jueony/build/rhwp-wrap/g127-sparse-c214161a' -Output 'build/nr25/nr09-4bde1a73-vs-f514be8b/cli-new'
~~~

실행 로그는 build/nr25/nr09-4bde1a73-vs-f514be8b/cli-run에 있다. inspect.jsonl SHA-256 b0d9f8b044b0626b5e2b838adbeb78fdb75894d60275b3fc2a5a4cce9098c305, environment.json SHA-256 46d546ddcd854192807b05d746a36366728a4339506a1c888191c0bb3dbd394e. 빌드·설치·사용자 GUI·프로필 변경은 없었다.
