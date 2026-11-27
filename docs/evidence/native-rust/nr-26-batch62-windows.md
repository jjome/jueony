# NR-26 62차 Windows 실행 근거

승인 기준 `14b84c5202e63c5749aa6e8d5537d8ab0f5cd808`. 실행 동결 `ad8ce09d311c83b1f6384a6796843d7ce4e9ce89`, 트리 `b37a8b3b9aa2c30e2d3830b4cc883052c35094e8`, 아카이브 SHA-256 `FDEABBECA42740D134A6081C73A85279FDC3DCDAAFE25163C9B9A075445E6A7F`. 공식 엔진 257 `ccf528d99a449241`. Windows GNU release, locked, offline, jobs 1. 소스 보정 없이 격리 전체 타입, 일반 전체 타입, 공식 래퍼, 격리 앱 한 번, 정규 시험 순으로 실행했다. 타입과 링크, 상위 runner 및 HWND driver exit 0. 개별 N004 실패는 아래에 별도 기록했다.

| 실제 exact 부모 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 | 19 | 0 |
| 공식 래퍼, G038 생성기 포함 | 4 | 1 |
| 정규 파일 및 loopback 라이브러리 | 3 | 0 |
| 합계 | 26 | 1 |

- N015 단일·그림 쌍(DPI 포함)·수식 재시작, Direct2D target-loss, 같은 프레임 수식·PNG, 메모리 혼합 선택과 동일 바이트 교체 거절, v11 두 순서와 양형식 재시작, 첫 프레임 소스 교체 거절이 통과했다.
- N007 수동 HWP 삽입·재열기·역삭제는 HWND와 좁은 공식 래퍼에서 통과했다. 기존 flat A036/A038 양형식 Agent 대조도 통과했다. 61차 병합 Agent 승인 실패 시험과 병합 Agent HWND는 현재 동결 범위에서 제외됐다.
- N029 저장된 쪽 나누기·현재 이력 이동·PNG 소유 및 저장 치수 각각 통과. N031의 4,000 스칼라 예산 및 8회 작업 뒤 최종 확인은 동일한 두 형식 정규 파일 exact 한 건에서 통과했다. 별도 compatible loopback cap, 활성 구역만 전송하는 대조, G083 읽기 동의 정책 변경도 통과했다.
- G038 공식 생성기 및 래퍼·HWND 양형식 모두 통과했다. 정상·보호 HWP/HWPX 네 파일은 생성 뒤 읽기 전용으로 봉인했으며 HWND 실행 전후 지문이 같았다.
- N004 첫 실행은 등록된 `#[ignore]`로 실제 실행 0회, `INVALID_COUNT`. 처음 원시 SHA-256 `5CB074F07A8CDE10DC51F6E0F88A0CA437924D9F2ABE8B4012FC735B0C09000C`. 같은 공식 래퍼 EXE를 새 폐기 프로필에서 `--exact --ignored`로 실행해 1건 exit 101. `table_spans.rs:719`에서 HWP 첫 반복의 저장·재열기 뒤 혼합 서식 형제 문단 `record_digest`가 달랐다. HWPX 반복까지 도달하지 못했다. 원시 `n004-ignored-rerun/test.log` SHA-256 `3FBF12C89432DB3A0973CA3E4EEBD865FD2EF167B2C4C2C4762064A21E4A4904`.

원시 경로는 `build/nr26/batch62`다. FQN·명령·실제 건수·exit·개별 지문을 담은 `results.json` SHA-256 `CC841CA5F1F05046F814760F90CE822245E9379B3C9E6265782DD5F0272C8AAE`. 격리 EXE `D9C0A32A07B8E84D50F0AFE765DEF398EBF6BC30AAC2A8C0796AA03D26C134C4`. 격리 타입 로그 `AF4915720DE8CDD575C6595C87A225BC5637CFE70CC37C84FF9967BF6CB2A455`, 일반 타입 로그 `2AC5A77F2EDBD82FA02768EF654204392E0F5AB501C6BFE069F8431482F43CBF`. 기존 시료 16개와 G038 신규 4개 모두 실행 전후 동일. G038 개별 지문 목록 SHA-256 `57FB8D13C59860DAB040BCA9F4F4C33767DB267BBA022D81A8D8D52689648603`. 이전 ZIP·로그 등을 포함한 별도 보존 680개가 모두 일치했다. 운영 설치 및 외부 서비스는 사용하지 않았다.
