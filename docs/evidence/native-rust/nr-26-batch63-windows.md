# NR-26 63차 Windows 실행 근거

승인 main `6ab2fd87b67279acc84041e473388c3934278ca2`, 실행 동결 `e8888da99c66c9a88f0aa1a348fbdc61f2ff77f4`, 트리 `bf181c4b5680ef69c23961527cf1a8283458c7cc`, 아카이브 SHA-256 `7CAD742E4E0852DD70E7F81F36A0E46DFBE5E1604CD7D474AA3A2187375D140B`. 공식 257 `ccf528d99a449241`, 준비 매니페스트 SHA-256 `51A72CACA05A4F5C6CC8EB43A2B6FB249E511ABA24DF3D6EB08B49EFB11F0390`. Windows GNU release locked offline jobs 1. 격리·일반 전체 타입과 공식 래퍼, 격리 앱 단일 링크, 정규 lib 링크는 exit 0. 주요 runner는 최초 목록의 N030 실패를 반영해 exit 1로 종료했다. 뒤이어 이미 링크된 같은 EXE에서 N029 우측 버튼 표적을 별도 폐기 프로필로 실행했다.

| 실제 exact 부모 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱, 별도 N029 포함 | 5 | 2 |
| 공식 래퍼, 날짜 통합 포함 | 4 | 2 |
| 정규 읽기 lib | 2 | 0 |
| 합계 | 11 | 4 |

- N014 그룹과 같은 문장의 직속 Rectangle을 구별하는 양형식 래퍼 2건과 N007 A036 실제 HWND의 소유자·선택 변경 거절이 통과했다. N007 원시 행 진단은 꼬리 본문 소유자와 헤더, 행 페이로드의 동일성을 확인했고 편집 직후 Y `202.00000000000003`와 저장 재열기 `202.0`을 기록했다. 이 실행은 병합표 Agent 승인 성공을 검증하지 않았다.
- N004 무편집 HWP 재열기는 원본과 동일했다. 다른 문단 편집 직후 형제 문단의 `line_segs.vertical_pos`가 0에서 1600으로 바뀌고 재열기 뒤 유지됐다. 형제 문단의 굵은 텍스트와 렌더 위치, 편집 직후와 재열기 화면은 같았다. 진단과 엄격 시험은 같은 원본 대비 `record_digest` 단언에서 각각 실패했다. 엄격 시험은 HWPX 반복에 도달하지 못했다.
- N029 단위 이동은 통과했다. 별도로 등록한 실제 우측 버튼 시험은 제출본 seed 준비에서 버전 개수 단언을 넘지 못해 버튼 자체에 도달하지 못했다. N031 정규 scoped wire·seed proposal 및 기존 양성 HWND는 통과했다. 새 n030 메뉴 시험에서 승인한 구역은 인덱스 1이었고 합성 응답은 구역 0을 제안했다. 앱이 그 제안을 제외해 후속 확인 드라이버는 단계 0에서 멈췄으며, 대기하던 루프백 소켓이 10035를 기록했다. N011 NFC 가져오기와 N010 한국어 주간 날짜 양형식 Agent·래퍼가 통과했다.

| 최초 실패 (각 exit 101) | 원시 로그 SHA-256 |
| --- | --- |
| N004 재열기 진단, `table_spans.rs:747` | `D1290D76DACC2520A1F71E165AA771C4886F1F55174C3B9DB506CDF9C76E7CB4` |
| N004 엄격 시험, `table_spans.rs:747` | `C6BB75F585278FEFAD14682615B7E5892E04875425C4FE04A3DB089B342698C4` |
| N031 n030 localhost, `window_model_agent_test.rs:237` WinSock 10035, `window_local_chat_test.rs:611` 후속 확인 드라이버 단계 | `9CF4101FE592A3EBF8FDF1486B1677650FDF1177451B6C01B7064B762E62FEEE` |
| N029 named-history 우측 버튼, `window_history_pair_test.rs:418`, `expected one submitted version` | `9E13CAE50558DEFB7A983E114C28CBE6F0857BE9D73832238D750E046C17B150` |

원시 경로 `build/nr26/batch63`, 별도 N029 `n029-right-panel`. 개별 FQN·명령·실제 건수·exit·원시 해시를 담은 `results.json` SHA-256 `E9BF1C129464A9E109785AA444C9D09D640DE70DB4061E204781B80712AC52C3`. 격리 EXE `BF163E1DDAA684A0AE67CD0ADBD596D3E60174318F3B5A0C59FFC5D4143EAC29`, 격리 타입 로그 `F16CD4FFDD427F00C174FA22E9CB6F879905782DD6D659F061F25608EAECB348`, 일반 타입 로그 `2E1250A8984A2E3B6BE790D6BA6583B4D7C0900849DEFDB46C45515E52FE5D1F`. 합성 시료 20개와 62차 원시 185개·페이로드 6개 및 그 사본을 포함한 보존 대상 1,062개에 지문 차이가 없었다. 시료 목록 SHA-256 `1F639CC48AE2434A9EE19F4DAED212E0A63A3B3A40FCA6A5B35A46586B1CF31B`. 운영 설치·외부 제공자는 사용하지 않았다.
