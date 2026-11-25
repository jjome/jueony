# NR-05 / NR-21 A031 빈 표 Agent 제안

기준 `3bf1a3d14fa0e7db4bffa39c505dfbff417515a0`. 메뉴 1681은 기존 **표 만들기** 대화상자로 행·열과 선택 너비를 로컬에서 입력받는다. Agent는 빈 일반 본문 문단의 캐럿만 지원하며 기존 빈 표 레시피의 크기 검사와 rhwp-wrap 생성 명령을 재사용한다. 같은 형식 사본에서 대상 쪽의 빈 셀 수·주소와 전체 쪽 수를 검사하고 사본을 저장·재열기한다.

기존 N045 전송 검토 뒤 고정 지시와 단일 슬롯 0 스키마를 사용한다. 모델이 제안하는 좌표·행·열·너비나 다른 슬롯은 허용하지 않는다. 편집 승인은 별도로 받으며 문서·탭·캐럿·형식·원본과 수정 금지를 다시 확인한다. 실제 편집은 한 Undo 항목을 만들고 기존 직접 표 메뉴를 유지한다.

고정 엔진 `2d33cc40da36477e`와 256패치로 빌드한다. 격리 Windows GNU 합성 표적은 실제 메뉴·확인창, localhost WinHTTP와 합성 키만 사용한다.

```powershell
. ./build/rhwp-wrap/a031-a032/env.ps1
cargo test @common --no-run
```

생성된 테스트 바이너리에서 `native_openai_a031_blank_table_menu --ignored --test-threads=1 --nocapture`를 실행한다.

양형식 각 11개 시나리오에서 종료 0. 로컬 입력 취소와 N045 전송 취소는 localhost에 연결하지 않았다. 잘못된 슬롯, 설정·좌표 주입, 편집 승인 취소, 리비전·탭·캐럿 변화, 동일 바이트의 외부 파일 교체, 늦은 잠금에서 표가 생기지 않았다. 승인 성공은 2쪽 중 둘째 쪽에 2×3 표를 만들었고, 한 번의 Undo 후 동일 형식으로 저장·재열어 표가 사라진 상태를 확인했다. 합성 원본 바이트를 보존했다.

같은 바이너리에서 직접 표 메뉴 회귀 a031_a032_new_table_and_cell_roundtrip_from_the_win32_menu도 종료 0. 빌드 로그는 build/rhwp-wrap/a031-a032/agent-build-3.log, 실행 로그는 build/rhwp-wrap/a031-a032/agent-isolated-win32-final.log (SHA-256 e6b7c6766c0258f388c0704669f88be4563ef3635ab2cccd6e40ead5553a8566), 실행 바이너리는 SHA-256 e90d9668490fd49f4b2f092aa1dd790d9523647958502232a0905006cdcf8c42. 실제 공급자, 실제 계정, 한글 2024와 전체 Cargo 모음은 실행하지 않았다.
