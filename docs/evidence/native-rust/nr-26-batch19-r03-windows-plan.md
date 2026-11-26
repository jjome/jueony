# NR-26 19차 R03 추가 검수 준비

원래 19차 후보 defefd049f1ed081325787aaa7d86c1de50a3ae5에 b2b88d9adf2677085afa7720c82c4ff56d4b7ffd를 충돌 없이 추가했다. 고정 후보 e3efb850b9c3843e8ddb7560cc8a60327cfcafa7, 트리 9f375f08877505f2967576023d8c58dc27262056. 원래 19차 ref와 근거 커밋 f38a3927d7c4395a0464a3c56218e53e8c960cd1을 보존했다. git diff --check 통과. 기존 257패치 ccf528d99a449241의 준비 스크립트·잠금 파일·정규 메뉴 선언이 동일하다. 기존 감사의 294개 ID와 중복 0을 유지한다.

별도 build/nr26/batch19-r03에 새 아카이브와 전개본, 입력 영수증 및 실행기를 준비했다.

| 파일 | SHA-256 |
| --- | --- |
| product.tar | 2ab46bbb963de0ce371fa6b41fbe5fd5a0b9f81f6e51ede5e24d19830aa2b116 |
| preserved-before.json | 252eaf7004763a91fbab08b74702f3d60fc30f21b642e3efd1e1bf029c9f3843 |
| run-core.ps1 | d05921a8b8abc0ca682a4e1aedacba29567d8e091bb218fd4c79a3ad84e9c710 |
| run-hwnd.ps1 | 4e9690e41e5c07f68003ae9af0639f929f214029c8abbf006bb5c6e44ebf2265 |
| r03-filter-source.log | 82ef07e5160a85c0b715d70a007b1d488f9f9ddbd0f4a038b053568dbd50528d |

이전 20개 지문을 모두 대조하고 원래 19차 아카이브·영수증·실행기 두 개·메뉴 감사·표적 로그를 더해 26개 항목으로 만들었다. 원래 19차의 HWND 8개에 아래 두 소스 표적을 추가한다. 실제 모듈 경로는 새 바이너리의 --list에서 확정한 뒤 독립 폐기 프로세스에서 각 하나씩 실행한다.

- failed_first_frame_allows_startup_retry_with_the_same_profile
- partial_window_startup_releases_owned_menu_without_posting_quit

두 스크립트 PowerShell 구문 검사 통과. #16 완료 신호가 오면 새 경로의 run-core.ps1로 같은 257 Cargo 프로필에서 기본·격리 타입과 단일 앱 링크 및 위 표적을 검증한다. 현재 Cargo, 링크, --list, HWND 실행은 미실행이다.
