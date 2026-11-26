# NR-26 50차 Windows 통합 검수

로컬 제품 `24d62762242dae6854fbed06e065a2d4c91d765a` 위에 `dba243416 0cff20f5 da157b2c5 fd53b87da faba94a89 52a361207 3dfee9a69 a29e8d178 d5a90695a 83a6c0140 1ef5942f1 9cfe1c940 90c862aed`을 충돌 없이 순서대로 적용했다. 원본과 적용 커밋의 stable patch ID 13개가 일치했다. G038 초기 시험은 교정 직전에 한 번 적용했다. 준비본 `9ded12f5`와 앱·엔진 차이는 N029 리비전 fixture 교정 한 파일이었다. 경로와 패치 대조는 `changed-paths.txt`, `preparation-delta.txt`, `patch-ids.json`에 있다.

- 고정 소스 `361fd559e94b245c20838f4c496e5d4ef5d7a63a`, 트리 `a66fa9128a324c27885bf02aa7e1a0c913b17eef`.
- 아카이브 SHA-256 `F0D9CEBE2E4F6D8CDCB8CE8EC50C1E24C64787B01C5C729EE5712FC7304E2FCC`.
- 공식 257패치 엔진 `ccf528d99a449241`, 매니페스트 SHA-256 `51A72CACA05A4F5C6CC8EB43A2B6FB249E511ABA24DF3D6EB08B49EFB11F0390`. 이 작업트리의 `build/nr26/batch15/source/build/rhwp-engine/source-ccf528d99a449241` 재사용.

Windows GNU `cargo check --release --locked --offline --jobs 1 --all-targets` 일반 및 격리/루프백 모두 0. 단일 격리 앱 테스트 링크와 기본 lib·공식 래퍼 빌드 모두 0. 앱과 파일 표적은 등록명을 확인하고 독립 폐기 프로필에서 정확히 한 표적씩 실행했다. 앱 실행기 1은 개별 시험 4건의 실패를 반영한다. 파일 실행기 자체는 0이며 개별 래퍼 시험 한 건은 101이다.

| 범위 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 | 12 | 4 |
| 기본 lib | 2 | 0 |
| 공식 엔진 래퍼 | 14 | 1 |

G012 실제 메뉴·키/메뉴 ID, B090 코드 조회·모달·삽입, N015 사각형 쌍과 세 개 대조, N037 합성 Gemini WinHTTP의 오래된 업무·도구 응답 거절, G113 기존 HWPX/양형식 대표 글꼴 대조, G091 강제 재시작은 통과했다. 기본 lib는 N015 기존 단일 그림 schema 4 및 새 그림 쌍 schema 9의 소유·지문 대조를 통과했다. 래퍼는 G038 교정 중첩 양형식과 평면 4건, G114 참조 양쪽 경계와 제거 제어, G091 geometry, G113 HWP 라틴 run·두 raw proof·양형식 선언 보존을 통과했다.

| 최초 실패 지점 | 관측 |
| --- | --- |
| N029 `window_history_summary.rs:377` | 첫 형식 조합의 정렬 보고·요약 단언 뒤 같은 편집기와 같은 문서 핸들을 비교한 대조에서 `SameDocument`. 49차의 `StaleVersion` 위치는 통과했다. |
| N015 그림 쌍 `window_tabs_test.rs:4577` | 재시작 자식에서 공통 helper가 두 PNG의 동일 바이트를 요구했다. 관측된 두 시료의 PNG 주석은 각각 `synthetic original`, `synthetic replacement`였다. helper 뒤 교체 거절과 후속 형식 단언에는 도달하지 않았다. |
| N015 단일 그림 `window_tabs_test.rs:4694` | 첫 선택 뒤 두 번째 그림 Ctrl+클릭에서 단일 그림 표시가 `None`이었다. 기대는 두 번째 그림 영역이었고 재시작 자식 실행 전 중단했다. |
| G113 HWP 메뉴 `window_body_font.rs:650` | 합성 업무 루트를 보호한 뒤 확인한 문서 리비전이 0에서 1로 증가했다. 보호 정책 연결 상태를 재현 로그만으로 확정할 수 없으며 정상 허용·저장 경로는 후속 단언까지 도달하지 않았다. |
| G113 래퍼 `body_fonts.rs:414` | HWPX 슬롯 적용·재열기·복원 단언 뒤 기존 HWP 전면 거절 대조가 `UnsupportedContent`를 기대했으나 이 단언이 실패했다. 이 시험 출력은 실제 반환값을 구분하지 않는다. |

원시 경로 `build/nr26/batch50`. 명령은 `cargo-test-command.json`, `approved-hwnd/*-command.json`, `optional-*-command.json`에 있다. `app-results.json` 및 `non-app-results.json`은 등록된 FQN, 개별 로그 SHA-256 및 종료 코드를 기록한다.

| 파일 | SHA-256 |
| --- | --- |
| type-regular.log | `AD386E7C445A9A2919952F519501818B825D4116F5A86BA24347F5D816D65596` |
| type-isolated.log | `5BE1DC4E5193B503290CF59839E3E7AB35298E098D6F19BC3B0FC8F05D2946D3` |
| isolated-app-tests.exe | `0B012A84855CDDBC5D6B28599F8E32947E7B4FE40F34BC1F27F98E7336CF500A` |
| optional-default-lib.exe | `57A089CE610805FCBBB15E94A26989A014CEDD22D72E2018F0DB5EF393A67E0D` |
| optional-wrapper.exe | `1FEDA5BE9E3A70AFB1AA901F712E6193EDB1994F12A714E5F12AB7AD77BE9620` |
| app-results.json | `713DDCC7439B067EE01421B4E979EF1C93EA4B1B772AB6560ABF9A30F014F52F` |
| non-app-results.json | `D8285C764878E338F1ED236BD6EA88FCDF9724203426B2469A4E5D3A62D2B545` |

48·49차 원시 결과와 e2b459cd ZIP을 포함한 기존 경로 3,545개와 시료 24개가 전후 동일했다. e2b459cd ZIP SHA-256은 `E2C3394946669C297B74DFFFE7BD8F989A5EBF830FA12371AD15229D8ACC3703`. 실제 외부 API, 사용자 자료·계정, 설치, 한글 2024 및 물리 장치는 미실행이다.
