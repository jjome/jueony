# NR-14 A021 지정 HWPX 검토 사본의 저장과 재열기

빈 직속 머리말·꼬리말을 검토할 때, 최초 열린 리비전과 사용자가 승인한 원본에 묶인 HWPX의 한정된 구조에는 전용 writer를 사용한다. 작업 권한과 탭·선택·문서 리비전, 원본 파일의 길이·신원·바이트를 확인한다. 검토 사본을 저장·재열기한 뒤 승인 적용 시에도 원본을 다시 확인한다. 허용 구조 밖의 검토는 기존 경로를 사용한다. [123차 원본 행 방출](nr-26-batch123-a021-first-body.md)

124차 writer 후보와 125차의 정규 259 대조는 모두 기존 시험이 미등록 공급자 ID `1865`를 메뉴 메시지로 보내는 단계에서 종료 101이었다. Win32 메뉴 디코더에서 선택 창이나 모델 작업자가 시작되지 않았다. 실메뉴로 등록되지 않은 A021 공급자 분기만 내부 명령으로 호출하도록 시험을 교정했다. [124차 최초 결과](nr-26-batch124-recovery-and-story.md)

## 125차 Windows 실기 6/6

| 표적 | 결과 |
| --- | --- |
| `a021_scoped_review_copy_preserves_bound_file_and_rejects_stale_or_outside_scope` | 실제 HWPX writer의 검토 사본을 저장·재열기했다. 같은 파일과 승인 범위 확인, 같은 바이트의 외부 파일 교체 및 범위 밖 거절을 검사했다. |
| `native_openai_a021_creates_empty_header_or_footer_both_formats` | 기존 내부 명령으로 합성 루프백 16개 상황을 통과했다. 두 형식의 취소·표시 쪽 변경·적용과 HWPX의 파일 교체·바이트 변경을 대조했다. 승인 적용, 사본 재열기, 포커스·본문 캐럿, 상속 시도 거절과 Undo를 확인했다. |
| `a021_regular_ai_menu_reviews_local_story_creation` | 실제 AI 메뉴 `1669/1670`에서 두 형식의 빈 선언 확인·취소·적용·재열기·Undo를 실행했다. |
| `native_openai_a022_deletes_only_direct_header_or_footer_both_formats` | A022 루프백 16개 상황을 통과했다. |
| `a022_regular_ai_menu_deletes_only_the_confirmed_direct_story` | A022 실제 메뉴에서 확정한 직속 선언만 삭제하는지 대조했다. |
| `win32_menu_ids_match_only_genuine_menu_commands` | 등록된 Win32 메뉴 ID의 명령 매핑을 대조했다. |

| 확인 파일 | 지문 |
| --- | --- |
| 봉인 소스 | 커밋 `68fc7e4f67c1d989688acc7b88460c63bb23b1ca`, 트리 `67a9be4e506680583f89608a4787224a2588904c` |
| 봉인 EXE SHA-256 | `dc49d53e827bf85eac41aca2d0b29138919fde027840f077686163de3ea1d025` |
| `a021-stock-control/actual/results.json` SHA-256 | `e7955c5574df0283b4e4cd9f553c1209d91ddd431fda978779da312a5cdf9e58` |
| `a021-harness/actual/results.json` SHA-256 | `bcc93f461233894706557854b8fc0ceb04d561aa8050b960422e86e7340a61c6` |
| `a021-local-menu/actual/results.json` SHA-256 | `187f8f76a5fc3a0f832157df42dd1749eaf00b0bcf55fb7cc2c94cc8d26726d6` |
| 정규 260 준비본 | `ed7cf5317d29dd09`, 매니페스트 SHA-256 `409a3f41a9a64bcf56dab29dfeb843feb616a30918ed4a1e5c971890b85fcfb8` |
| 정규 writer 패치 SHA-256 | `b38284dfeefc7d9c1a73bffdbf6a04389c223e1f65d834859c0795a02f7dd57a` |

정규 259 뒤에 writer 패치 하나를 등록했다. 줄바꿈이 섞인 최초 작업 파일로 한 차례 준비한 뒤, Git이 기록한 LF 패치로 `Build-DocumentEngine.ps1 -PrepareOnly`를 다시 실행했다. 이 정규 260 소스 2,118개는 실행에 사용한 격리 엔진과 바이트 단위로 일치했다. 변경된 엔진 소스 7개와 앱·래퍼 소스 5개도 봉인 Git 트리의 줄바꿈을 정규화해 대조했다. 원시 결과는 격리 작업 트리 `build/nr26/batch125-runtime`에 있다. 이 검증은 A021의 공개 로컬 메뉴와 합성 공급자에 대한 내부 진입 범위다. 실제 공급자 계정과 A021 공급자 메뉴 노출은 별도 범위다.
