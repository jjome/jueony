# NR-26 60차 Windows 실행 근거

승인 main `832b282ba936180388e1685cd2857bb2201e940c`와 후보 기반 `f52a3f9cb` 사이의 차이는 문서다. 실행 소스 `560fcbd35aec4f4f310217aa20863db1aac488dc`, 트리 `0189cc92b0bb0db0c0e87ddfe88bedf5ca71c423`, 아카이브 SHA-256 `68A9D8166C63E3F3DDD2A05A1D62DC4C0D6E80D7E91E96EC49EEF8B2BA031DCB`. 공식 257 `ccf528d99a449241` 준비 매니페스트 SHA-256 `51A72CACA05A4F5C6CC8EB43A2B6FB249E511ABA24DF3D6EB08B49EFB11F0390`.

Windows GNU release, locked, offline, jobs 1로 격리 전체 타입, 일반 전체 타입, 공식 래퍼, 격리 앱 한 번 링크 및 실행 순으로 진행했다. 타입 두 구성과 앱 링크는 exit 0. 첫 시도는 junction 생성 권한에서 중단됐고 승인된 실행으로 동일 아카이브를 사용했다. 최종 드라이버 exit 1은 앱 시험 세 건의 exit 101을 반영한다. 운영 설치, 외부 서비스 및 사용자 자료를 사용하지 않았다.

| 등록된 exact 부모 기준 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 EXE | 21 | 3 |
| 공식 래퍼 lib 및 cell_endnote_owner | 9 | 2 |
| 합계 | 30 | 5 |

N007 공식 래퍼의 HWP 공개 삽입·역삭제와 짧은·명시형 헤더, HWPX 참조 진단이 통과했다. 실제 병합 HWND 시험은 HWPX 및 보호 HWP에서 삽입 거절, 개정·Undo·원본 보존 검사까지 진행한 뒤 HWP Agent 사전 검사에서 멈췄다. 해당 표적의 HWP 수동 삽입, 동형 저장·재열기, 역삭제와 Undo/Redo는 도달하지 못했다. 승인 단독 시험의 `PreflightReadback`은 복사본의 열기와 페이지 대조에 공통으로 사용되어 원시 로그로 세부 단계를 더 좁힐 수 없다. 기존 A036/A038 메뉴는 통과했다.

N032의 실제 버튼 저장·재열기 후 중복 완료, busy와 읽기 대조, N021 두 보정 표적과 구역·미주 대조가 통과했다. N015 같은 프레임 수식·그림, 그림 쌍, 수식 재시작과 Direct2D target-loss는 통과했다. 단일 그림은 기존 새 프로세스의 첫 복원 단언에서 실패했다. N016 소유권, G113 한글 양형식, G091 강제 재시작·한글은 통과했다.

| 최초 실패 (exit 101) | 원시 로그 SHA-256 |
| --- | --- |
| `native_n007_hwp_disjoint_column_manual_menu_and_agent_preflight`, `window_agent_simple_column_wire_test.rs:65`의 prepare 성공 단언 | `3A5DFCE4A46EE3D3231D132EF74A0F8C4BD061A4532601B1954752DB7B43E5D8` |
| `n007_approved_hwp_disjoint_column_round_trip`, `agent_simple_column.rs:66`의 `PreflightReadback` | `496A80F2BA9DB4680EEC95DD73CD2C6B5088C1939C5CC9DB48AD9A712077BDAA` |
| `picture_boundary_restarts_only_the_last_explicit_owner`, 자식 `window_tabs_test.rs:4840`에서 기대한 그림 선택 대신 `None` | `009B2EFB257EB4B925AB6624805A931337A76F239463EC78DB5DD03A963819FE` |
| 기존 `n007_disjoint_column_in_a_vertical_merge_hwp`, `table_columns.rs:913` 표 메타데이터 | `A5541C279BAFB6B7A5EF865ABA26F4C196D4F3B072C43784EA86994C096E9085` |
| 기존 `n007_disjoint_column_in_a_vertical_merge_hwpx`, `table_columns.rs:920` 셀 대조 | `3B231D081CC22BC200840E43D8EB1247431970EF1CFB7B7DA053D6DFE5AA014E` |

원시 명령과 FQN, 부모·자식 실행 기록 수, stdout/stderr SHA-256은 작업트리의 `build/nr26/batch60/results.json`에 있다. SHA-256 `7D64414F7096739E749DB8BD353DA8FD305D8655ED3F7E86388F535E1DC3DF55`. 격리 EXE SHA-256 `FB98E79C91CD74364974499990F2B4C13BE7844555C7BC0A8B7A16831796DF7F`. 격리 타입 로그 `DBF5606AD31739A624A30432E3AFD253E3E6FC7A7834988AD732FB89F9210AC4`, 일반 타입 로그 `766D32B8E62FE0A6966B3BA6A71A0D69112A80E717EAE540A914BAE16091D55A`. 새 폐기 시료 16개와 이전 ZIP·시료·근거를 포함한 보존 목록 659개 모두 전후 지문 차이 0개였다.
