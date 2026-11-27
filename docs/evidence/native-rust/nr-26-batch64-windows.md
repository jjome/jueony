# NR-26 64차 Windows 실행 근거

승인 main `4f905d1178e0cac451f92b9e43f467ea338664b3`, 최초 동결 `7f46b1a22d24004f97c47e588be75631ec0c2e0b`. 최초 격리 타입 exit 101. N010 `TableDateStep` import가 `domain/services/editing.rs:1592`, `host.rs:1436`, `jueony.rs:1797`의 새 경로에서 빠져 E0425 세 건이 발생했다. 최초 `build/nr26/batch64/type-isolated.log` SHA-256 `8736DD1FE0B3ACA1B43CDAEB70A5F19D75962F980904C9DBB48D47A339FAF536`.

세 경로에 타입 import만 추가한 `a0966b64e4e26dcc3b5460d2eda7d23e972863da`를 별도 실행했다. 트리 `970365259ca6e305acfb0b61145cb4fd071691d0`, 아카이브 SHA-256 `722276A020CE0EE6BD6158C32E44538F527A74DB8C54B9F26F1B16FD7D0BB111`. 공식 257 `ccf528d99a449241`, Windows GNU release locked offline jobs 1. 격리 전체 타입 → 일반 전체 타입 → 공식 래퍼 → 격리 앱 단일 링크·개별 시험 → 정규 lib 순서. 두 타입과 링크 종료 0. 아래 집계는 import 보정본에서 실제 실행한 부모 exact만 센다.

| 범위 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 | 15 | 0 |
| 공식 래퍼 및 table_dates | 3 | 1 |
| 정규 lib | 1 | 0 |
| 합계 | 19 | 1 |

- N015 같은 프레임 두 수식의 양형식 선택 순서, 단일 그림·v9 그림 쌍·v10 수식·v11 혼합 재시작, 첫 프레임 소스 교체와 Direct2D 대조가 통과했다.
- N029 양형식 위 여백은 본문 이동을 만들지 않았고 실제 named-history 우측 이동 시험도 통과했다. 저장된 쪽 나누기·현재 이동·원본 및 이력 보존 대조를 확인했다.
- N031 수정된 로컬 seed 시험에서 승인된 구역을 사용했고, N010 수동 2×2 메뉴·공식 두 행 래퍼·기존 주간 Agent와 날짜 래퍼가 통과했다. N037은 합성 WinHTTP의 혼합 내용·도구 인용 방어를 통과했다.
- N004는 폐기 사본에서 형제 문단 행 위치를 원복한 뒤 재조판·저장·재열기 검사가 통과했다. 기존 엄격 진단 두 건은 이번 집계에서 제외했다. 이 결과는 시험용 복원 증명이다.
- N007 새 스냅샷 재합성 probe 1건은 exit 101. `table_columns.rs:808`에서 live/readback 대조와 양쪽을 재합성한 뒤 대조가 모두 false였다. 각 쪽은 자신의 재합성 전후 레이아웃이 동일했다. 최초 원시 SHA-256 `DFDBF55CE3A46A5B2CF635C53234C9729BAA56E2B5AC97796D0A081A1831628E`.

원시 경로 `build/nr26/batch64-import-fix`. exact FQN·명령·실행 건수·개별 해시를 담은 `results.json` SHA-256 `8D948DCC9363A66A7DE47EB5C92BBA282B181C15401EE6FA9CAF9A4193D96E40`. 격리 EXE `72BF8933553C5A4FF232BABBDC0F3B653BDE6AA5D23473CF9F6D9C2CF9DB0838`. 격리 타입 로그 `60014F10AAA23B11D754154A10E51C6BF017AD92C8F2E13BE0C0BEA2003DB8A2`, 일반 타입 로그 `F0D3606D3C3E49F62CFD16F1CC8334239B099466C36CADA4113A69B01A6CEDAB`. 폐기 시료 20개와 원시 파일·최초 실패를 포함한 보존 목록 1,324개는 전후 지문 차이가 없었다. 운영 설치와 외부 제공자는 사용하지 않았다.
