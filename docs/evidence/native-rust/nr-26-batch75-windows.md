# NR-26 75차 Windows 통합 검수

실행 소스와 대조한 N029 이름 붙인 이력 요약과 기존 위치 이동을 `main`의 `8606fa90c`에 반영했다. 새 N016 형제 셀 시험은 최초 HWP 실패 뒤 보류하고 기존 직접 셀·중첩 셀 보존 범위를 유지한다. 작업 저장소 `build/nr26/preserved-batch75-verification`에 실행 로그와 검증 파일 83개를 지문 대조 후 보관했다.

- 승인 코드 `ef46401eb7d1c257b0dfa662941e39ec7b356613`. 검수 소스 `b43f4634f40cf9521255e80f0d577b1c159cfc9b`, 트리 `9a4687949c2cd669d4140ff9c9edd9d19af97cad`.
- 공식 rhwp 257패치 `ccf528d99a449241`. Windows GNU release, offline, locked, jobs 1. 이전 캐시의 독립 사본과 합성 문서 및 폐기 프로필을 사용했다.
- 일반 및 격리 전체 타깃 타입 검사와 두 앱 시험 바이너리 링크는 모두 종료 0. 정확 표적 5개를 독립 실행해 4개가 통과했다. 격리 각 표적은 부모와 자식에서 각각 1건이 기록됐다.

| 구성 | 정확 표적 접미 이름 | 종료 |
|---|---|---:|
| 일반 | `history_summary_reports_verified_weight_alongside_text_change` | 0 |
| 일반 | `current_history_summary_can_jump_past_a_saved_only_paragraph` | 0 |
| 격리 | `n016_depth_two_sibling_fields_have_distinct_read_only_frame_owners` | 101 |
| 격리 | `native_deep_input_field_boundary_survives_restart` | 0 |
| 격리 | `native_root_cell_input_field_view_reopens_in_both_formats` | 0 |

새 N016 시험은 첫 HWP 합성 시료의 프레임 표시 전 단계인 `src/window_cell_input_field_test.rs:151`에서 `resolver.contains_cell(path, leaf)` 단언에 실패했다. 새 형제 누름틀의 프레임 소유자·선택 검증과 같은 시험의 HWPX 단계는 미도달이다. 자식 프로세스의 101을 부모도 실패로 기록했다. 이전 중첩 재시작 경계와 HWP/HWPX 직접 셀 재열기 대조는 통과했다.

원시 증거는 이 검수 작업트리의 `build/nr26/batch75`에 있다. `results.json`에 전체 등록명, 명령, 개별 종료 코드와 표준 출력·오류 SHA-256이 있다. 시료 26개는 실행 전후 SHA-256이 일치했다.

| 증거 | SHA-256 |
|---|---|
| `product.tar` | `3c2c56e4213149b837ffd26d348413985b453040ae5fe7a8a42c93363b546746` |
| `results.json` | `a1ad0237d17e8fdba62eb1d61af423e0027dc4ebf33a68fc2f5f81718444225d` |
| 최초 N016 실패 stderr | `1856afa176a8eddef39d2546d63df21d776c785253a3146e61e01a918afa1009` |
| 격리 타입 로그 | `224a657a52ee45485e962e8e37bd41da402277834c8e866e1b3e85ebef6a07b3` |
| 일반 타입 로그 | `ab6736001a9922ff9e37c5083c5e13bd59070780ac216f1ae81d64110ae82200` |
| 격리 시험 EXE | `d2d9a7b2c67533b2d458994839b519ad02cd4d42ef96e958bca408cf3c0be6da` |
| 일반 시험 EXE | `0ba405ccf979b3dd3b66d9217c0489d095147050dd6102f4030d2af3be03ee16` |

74차 원시 증거와 기존 ZIP을 포함한 보존 목록 3,536개 파일의 SHA-256은 실행 뒤 다시 대조했으며 차이는 0개였다.
