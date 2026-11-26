# NR-26 28차 Windows 통합 검수 준비

로컬 main c12e60998c3ada7d1bb25b7a4294e7c9279cb479에 R03 faf5943aad68397ac097b824492b36b028f89498을 충돌 없이 적용했다. 고정 후보 cb29d1b2db655d0628d1b85bd91b616c5bbdc8e3, 트리 43dff4058cb6433de8fd13b47ef0eb667e710168. git diff --check 통과. #11 AI 이력과 #05 각주 후보는 다음 순번 결정 대기다.

공식 257패치 ccf528d99a449241과 준비 매니페스트 SHA-256 51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390을 확인했다. 27차 대비 공식 패치·Prepare 스크립트·앱 Cargo.lock이 같다. 메뉴 ID 294개 중복 0. 27차 보존 영수증 709개를 재대조하고 EXE·실행 로그·시료를 포함한 762개를 새 지문 목록에 기록했다. 새 합성 시료 4개도 기존 SHA-256과 일치하며 읽기 전용이다.

| build/nr26/batch28 입력 | SHA-256 |
| --- | --- |
| product.tar | 324df21130826d17a18cb75bacf1edad3dbb1fa9af0a02242c3ed2cb4b67678c |
| preserved-before.json | 7b5246563da32678316e2af555e6dd1ec220d5e34c9192e876a445f25b0c665d |
| fixture-before.json | 552aab6577433e7a1a21722db49f1886b5cf78d7d0dfcebe0b258a5c6e7d6b73 |
| run-core.ps1 | aa48adcf2b28446b02c65c256e468eacfe5f0be565883824943469b9cf529c5f |
| run-hwnd.ps1 | f8a0e7b571cd5baa8cd22f9ced2083c0d5b81a38619931872ba914b5a62a43bc |

소스에서 확인한 표적은 closing_window_retires_its_request_before_owner_drop, failed_first_frame_allows_startup_retry_with_the_same_profile, partial_window_startup_releases_owned_menu_without_posting_quit, n032_regular_menu_reads_and_replans_without_document_edits다. 새 R03은 HWND 파괴 시 합성 요청·타이머 정리, 기존 두 시작 시험은 첫 프레임 실패 뒤 재시도와 소유 메뉴 해제를 확인한다. N032는 기존 지연 합성 응답과 업무 왕복 거절을 포함한다.

기존 오프라인 Windows GNU release 일반·격리 cargo check --locked --offline --jobs 1과 동일 257 그래프의 단일 저메모리 앱 링크를 준비했다. 실행 시 --list로 정확한 모듈 경로를 확정해 각 별도 폐기 프로세스에서 1개씩 실행한다. 두 PowerShell 구문 검사는 통과했다. 이 준비 시점에서 타입·링크·실제 등록 및 HWND는 미실행이다.
