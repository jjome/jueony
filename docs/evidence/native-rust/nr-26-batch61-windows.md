# NR-26 61차 Windows 실행 근거

승인 기준 `7384c2d9726e130f3ec7f6c8abb50b665b6bb82b`, 최초 동결 `112204c6c93961f607491c0e6068656c41a9249a`. 최초 격리 타입은 exit 101, `window_agent_simple_column_wire_test.rs:26`의 E0308. `on_worker_desktop`의 `fn()` 자리에 `agent`를 캡처한 클로저가 전달됐다. 원시 `build/nr26/batch61/type-isolated.log` SHA-256 `F1802BC68CB6CEED075ADF502DEB7EDEB601620A4AC39DD4A9620AF4907EA3BB`.

실행 소스 `8e3bc564644bf500f40a4ae682edd514be572a1e`, 트리 `9859d4d6396de35814fc67d4f832b328d039e75a`, 아카이브 SHA-256 `5221773F8BB066347466433A0AAE857C5CAFD957B1EB0E1DB5C5117F7443C9C1`. 시험 콜백의 mode만 const bool로 옮겼다. 대체 보정 `32a7aac222113a2c17a9536a6cf8309151a6164b`와는 해당 시험 파일 한 개만 다르다. 대체 보정은 소스 대조와 아카이브 준비까지 했다. 아래 실행 집계는 `8e3bc5646` 기준이다.

공식 rhwp 257 `ccf528d99a449241`, Windows GNU release, locked, offline, jobs 1. 격리 및 일반 전체 타입, 공식 래퍼, 격리 앱 한 번, 기본 앱과 N031 파일을 순차 실행했다. 타입과 링크는 모두 exit 0. 격리 harness의 실패를 보존해 전체 runner는 exit 1로 닫혔다. 합성 문서, 임시 프로필 및 로컬 시험 포트만 사용했다.

| 실제 부모 exact | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 | 10 | 2 |
| 공식 래퍼 lib 및 cell_endnote_owner | 9 | 2 |
| 기본 앱과 N031 파일 | 1 | 1 |
| 합계 | 20 | 5 |

N007 수동 HWND의 HWP 삽입·동형식 저장 재열기·역삭제·Undo/Redo 및 보호 대조가 통과했다. 공식 HWP 좁은 왕복과 짧은·명시형 헤더, HWPX 참조 진단도 통과했다. Agent HWND는 병합 셀 소유자 해석에서 멈춰 승인까지 도달하지 못했다. 정규 승인 시험의 HWP 사전 검사는 첫 비교를 통과했으며 편집된 shadow와 저장 후 재열기 사이의 두 번째 조판 대조에서 `PreflightReadback`이 발생했다. HWPX는 `ProtectedRange`를 반환했다.

N015 단일 그림 재시작, 새 혼합 선택 양형식, 수식 재시작 및 같은 프레임 수식·PNG와 Direct2D target-loss가 통과했다. 그림 쌍은 새 프로세스에서 복원되지 않았다. N031 기본 `--test native_n031_read_loop -- local_read_loop_is_bounded_and_read_only_in_both_formats --exact` 1건에서 HWP/HWPX 읽기 전용, 4,000 스칼라 소진과 개별 승인 503 재계획을 확인했다. N016 및 G091 재시작·한글 대조도 통과했다.

| 최초 실패 (exit 101) | 원시 로그 SHA-256 |
| --- | --- |
| `native_n007_hwp_disjoint_column_agent_menu`의 `window_agent_simple_column_wire_test.rs:113`, 병합 셀 소유자 불해석 | `5ACE297CDA9C6292AD0676AE69EC4E3AD27AD2F1964695545F363F598B3F125A` |
| `n007_approved_hwp_disjoint_column_round_trip`의 `agent_simple_column.rs:107`, 저장 후 재열기 조판 차이. 원시 로그에 양쪽 레이아웃 포함 | `464376F7DAE6AFFC0EFD0DFD72E59238FD4CDDB364C73A9A0D2D19DD0CC738B3` |
| `n015_inline_picture_pair_restarts_exact_click_order_in_both_formats`의 자식 `window_tabs_test.rs:4843`, 두 그림의 선택 대신 `None` | `00C858C06B15F96DD06C8D8B868E196EDDD769D458C5E5B0D2F93E59FE6187BD` |
| 기존 엄격 HWP 병합표 진단 `table_columns.rs:913` | `E511FA8126EFC265EC45B5236F678FFAE1DFDC0B183A56D031CE43A9885AA971` |
| 기존 엄격 HWPX 병합표 진단 `table_columns.rs:920` | `9F13CE0511B6A64F5BFE81997A5B18AD1CCCD6B5D90049736D769625A3C9C525` |

원시 경로 `build/nr26/batch61-callback-fix`. `results.json`은 정확 FQN, 명령, `running 1 test` 기록 수, 개별 exit와 원시 해시를 담는다. SHA-256 `78643090E0CD7EB6926687E1C700CCFB1E0635D96B7918121FDD6B72E108A900`. 격리 EXE `741E764EB302855B7B3941BB4DDC2ADF791F196E003B2878D2920C48F6B471CC`. N031 원시 로그 `930D897D24EFF795C85012D62699712A40CC23A35360D7F53A877D5B7054739D`. 시료 16개 목록의 전후 SHA-256 `AA05E8C8DA1F60179AC1EF3F16288797B6587E9055131580C33C23644AF16045`. 별도 보존 목록 668개도 지문 변화 0개였다.
