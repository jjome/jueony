# NR-09 · 50차 슬롯 73쪽 포터블 제목 창 관측

2026-11-27 KST. [5cd7a740 준비 절차](nr-09-e2b459cd-portable-open-preflight.md)의 4bde1a73·e2b459cd 추출 키트, 257패치 엔진, 73쪽 HWP/HWPX 및 실행기를 그대로 사용했다. 실행기가 바이너리·패키지·엔진·입력 지문과 빈 폐기 Known Folder 가드를 매 시도 확인했다. 모든 창 관측 행은 시작한 PID의 정확한 문서 제목과 편집기 정상 종료 코드 0 및 원본 해시 재확인 뒤 기록됐다. 첫 페인트와 캐럿은 계측하지 않았다.

| 관측 | 4bde1a73 (ms) | e2b459cd (ms) | 판정 |
| --- | ---: | ---: | --- |
| HWP 첫 관측, 이전→최신 | 6,729.278 | 6,303.092 | 이전 키트와 겹친 호스트 CPU 38.52%로 쌍 제외. 수 초 지연의 원인은 분해하지 못했다. |
| HWPX 첫 관측, 최신→이전 | 236.783 | 212.066 | 유효 첫 쌍 1개. 관측과 겹친 CPU 최대 29.22%/19.88%. |
| HWP 웜 쌍 1, 최신→이전 | — | 246.667 | 최신 관측과 겹친 CPU가 37.02%였고, 이전 키트는 직전 CPU 44.59%에서 시작 전 중단. |
| HWP 마지막 재시도의 쌍 0, 이전→최신 | 370.814 | 216.640 | 이전 관측과 겹친 CPU 65.82%로 제외. 재시도는 OS 캐시를 비우지 않았으므로 최초 관측과 합산하지 않았다. |

호스트의 연속 두 저부하 표본 후 시작한 첫 시도는 HWP 실행 직전 CPU 49.37%에서 중단됐다. 두 번째는 다섯 연속 저부하 표본 후 시작했고 HWP 웜 쌍 1 중 중단됐다. 마지막은 두 연속 저부하 표본 후 시작했고 HWPX 실행 직전 CPU 38.20%로 중단됐다. 실행기 종료 코드는 세 시도 모두 1이었다. 호스트 표본 109개에서 컴파일·링크 관측은 0개였으며 CPU 3.44–83.90%, 가용 메모리 2,624,188–3,418,584 KiB였다. CPU 변동은 관측됐지만 프로세스별 원인은 확인하지 않았다. 유효 웜 쌍은 두 형식 모두 0이므로 웜 p50과 범위는 산출하지 않았다.

원시 로그는 전용 작업트리의 `build/nr25/nr09-portable-e2b459cd`에 있다.

| 로그 | SHA-256 |
| --- | --- |
| fingerprints.json | d0e5198542928f7494e4bbcdd4b4c7b27f55d404fb83e72ff958cb9066b7a8bb |
| preflight-slot50/preflight.json | 167d9ac9c1cd654b2d513f9e7a611025dd41ca08e9fe784652137297104bbf86 |
| slot50-host.jsonl | 149cd781da53c7341073c3e712b6026c8726e5a9857472b8b2732d4baf246c2a |
| opens-slot50/load.jsonl | dd60172da8ec75c521b25d2b220db1ed2865a06b5542407b6bdd4ee47d83f6bf |
| opens-slot50-retry/load.jsonl | b49f33196265359600c558160a01dd79ac6c521bb0cf3be56944bfd5f2d42886 |
| opens-slot50-retry/opens.jsonl | 6db8a04e59ec011401ddad1924fab5b71fa2714c96065ae114d9bb984f6fb0e1 |
| opens-slot50-final/load.jsonl | 5af4f651b8ac1765184dcffc132429a9ef591d351abeed398cc9189c16e3fa73 |
| opens-slot50-final/opens.jsonl | 0ba9b611a8c828343b9b235974375548a825aa7ab08b510907b101043c5d9289 |
