# NR-26 59차 Windows 실행 근거

- 승인 main `a6cdddabcbc8e76c54685e5c73b8e5081a0b45a9`, 동결 소스 `b5cd2613142e416e785b54c4eb1a72aa80802608`, 트리 `a98f4ca87c72c09bee20fb8fb0f3d53dcca4266e`. 기준 대비 15개 커밋. 아카이브 SHA-256 `15C949FA04BA00818ECBCE2B8F1D29B2ED30DC6478767529C846E6FD4A4AA0D5`.
- 공식 rhwp 257 `ccf528d99a449241`, 준비 매니페스트 SHA-256 `51A72CACA05A4F5C6CC8EB43A2B6FB249E511ABA24DF3D6EB08B49EFB11F0390`. Windows GNU release, locked, offline, jobs 1. 격리 전체 타입 → 일반 전체 타입 → 공식 래퍼 → 격리 앱 단일 링크 및 개별 실행 → N016 외부 파일 두 개. 타입 두 구성과 앱 링크 종료 0.
- 원시 로그와 명령, 등록명, 개별 종료 코드는 작업트리의 `build/nr26/batch59`에 있다. 합성 문서와 별도 폐기 프로필을 사용했다. 운영 설치와 외부 서비스는 검수 범위 밖이다.

| 실제 exact 실행 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 부모 | 15 | 2 |
| 공식 래퍼 lib 및 cell_endnote_owner | 9 | 2 |
| N016 독립 파일 | 2 | 0 |
| 합계 | 26 | 4 |

N016 양형식 HWND 읽기·선택 소유와 오래된 결과 거절은 부모와 등록된 자식에서 각각 1건 통과했다. 독립 파일 시험 `n016_verified_file_generation_survives_process_restart`와 `n016_cell_endnote_selection_restarts_with_exact_file_generation`은 각각 1건 통과했다. 부모의 실제 새 프로세스 계약은 양형식 복원과 오래된 파일 세대 거절을 확인한다. 55차 계보의 시료 여덟 개를 폐기 경로로 복사했고 여덟 지문과 기타 입력 88개 전후 지문이 모두 일치했다.

G113 한글 HWP/HWPX는 실제 `VK_RIGHT` 뒤 논리 끝에서 이어쓰기, Undo/Redo, 원본 및 보호·셀 거절까지 통과했다. HWP Latin과 기존 HWPX 대표 메뉴도 통과했다. N021의 미주 및 구역 간 읽기 전용 대조는 통과했다. N021 본문·직계 셀의 두 실패는 아래와 같다. G091 typed/한글, 일반 Ctrl+Enter, N015 수식 및 그림 쌍과 N044 대조도 통과했다.

공식 래퍼의 N012 동일 CharShape 출처, N007 새 HWP 전체 왕복과 짧은·명시형 진단, G113 및 N016 정확 소유 표적이 통과했다. N007 HWPX paraIDRef 진단은 기존 p@id 3과 원문이 남은 p@id 4를 구별해 출력했다. 기존 병합표 완전 동일성 진단 두 건은 아래와 같이 실패했다.

| 최초 실패 (모두 exit 101) | 원시 로그 SHA-256 |
| --- | --- |
| `n021_ctrl_shift_edges_stay_in_direct_cell_in_both_formats` 초기 `GetFocus()`가 null, `window_g019_test.rs:36`. 키 검증 전 | `A69FCE396BF5C0232E85F4A9AF5F4E79E9CF3F57E787C5E67860EA34B7092B0B` |
| `native_g110_shift_line_edges_preserve_body_selection_and_sources`의 Ctrl+T 뒤 탭 ID 불변, `window_word_delete_test.rs:866`. 이후 경로 미검증 | `524E32D9BCFC7D8056E3DF210F0538D72977824CE6605E64DBA55D74D3BB4E83` |
| `n007_disjoint_column_in_a_vertical_merge_hwp` 표 메타데이터 차이, `table_columns.rs:711` | `37195B6EBDF141E283A3C60CE52B9F0749A5ED150F8ACDDCABF0A1F7281A2621` |
| `n007_disjoint_column_in_a_vertical_merge_hwpx` 셀 (0,2) 헤더 차이, `table_columns.rs:718` | `4C28C0184AB69552C266F93BCD0251F6BBE418CE859781D6522A97E97C1B01F0` |

| 산출물 | SHA-256 |
| --- | --- |
| `isolated-app-tests.exe` | `F96E9F98DE51C2139503D66C4EF3EF81067B2DFAF41B990700680A6BFBD80F68` |
| `type-isolated.log` | `6D819DC4FCED828984718B11C4BCEDA7E07BDBF7D023452444D6FD753BA70145` |
| `type-regular.log` | `94BAFFF706C761FC95CC4C3A435C281AD3DD007405F55AAC3E12DA37A4D9F170` |
| `app-results.json` | `1EA2A947A9D4B48BD533918E370AD03CF73C406A872F5177EC67889DD18F448E` |
| `wrapper-results.json` | `33840109CB7BC6D81258440BBCCC0F3A1CC7DC1934C884B2E86B65E0D6FBB9CA` |
| `non-app-results.json` | `959253287FDB02EEA2F17D5F3992B3BF5C98C1F079CF00F08B15E94A53E25FF0` |

보존 목록 5,215개는 독립 파일 시험 종료 뒤에도 SHA-256 차이 0개였다. 전후 목록은 preserved-run-before.json과 preserved-after-optional.json이다.
