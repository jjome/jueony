# NR-07·NR-19 설치·출력·기관 검사의 검증 경계

2026-11-24 · 검증 기준 `837175fd`

## G124·G125 기관 감사와 위치 이동

기존 `jueony-doc audit`는 읽기 전용이다. 중첩·병합 셀의 전체 표 소유 경로와 쪽, 셀 범위, 원문 문자 범위를 출력한다. 네이티브 화면에는 감사 결과 목록에서 해당 위치를 여는 연결이 없다. 화면에서 이미 지원하는 중첩 셀 이동은 같은 격리 Win32 테스트에서 원본 HWPX와 이 원본에서 생성한 HWP를 각각 사용한다. 깊이 2 중첩 표를 좌표로 클릭하고, 이모지 뒤까지 키보드로 이동하며, 다시 열었을 때 캐럿과 F5 블록이 돌아오는지, 원본 바이트가 유지되는지를 확인한다.

실제 기관 문서·업무 서식에서 글꼴 정책, 병합·중첩 표와 경계 초과, 출력에서의 읽기 순서를 함께 대조하는 검증이 남아 있다. 원본 제공 범위와 기관에서 요구하는 글꼴·서식 기준이 필요하다. 감사 결과 클릭을 연결하려면 검사 시점의 문서 버전과 쪽, 전체 경로, 셀의 정식 주소를 확인한 뒤 기존 셀 캐럿 경로를 사용해야 한다. [CLI 검사·셀 경로 근거](nr-19-table-cell-projection.md)

## G130 설치 MCP

`03701a3c`의 설치 CLI로 로컬 stdio 초기화, 도구 열거, Windows 명시 승인·취소, 선점된 대상 보존, 결과 SHA-256을 검증했다. 실제 외부 MCP 클라이언트 등록과 기관 관리 환경의 허용 폴더·승인창 정책 검증이 남아 있다. [설치 키트 기록](nr-25-main-03701a3c-mcp.md) · [로컬 승인·저장 계약](nr-19-mcp-approved-copy-contract.md)

## NR-07·G127 실제 인쇄

합성 WinRT PDF와 GDI 메모리 DC에서 홀짝·역순, 1·2·4쪽 배치와 빈 칸을 검증했다. 실제 프린터에서는 장치·드라이버가 지정된 후, 제출 권한 아래 같은 입력으로 용지·방향·여백, 물리 치수와 잘림, 시트 순서, 취소 결과를 확인해야 한다. 한글 2024 출력과 물리 조판·텍스트 접근성 대조도 남아 있다. [양형식 독립 PDF 확인](nr-07-cli-pdf-poppler.md)

## 837175fd 격리 Win32 재검증

`cargo test --release --locked --offline --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests native_nested_caret_and_f5_block_restore_in_both_formats`로 테스트 바이너리를 빌드했다. 기본 샌드박스 실행은 격리 데스크톱 생성 시 `0x80070005`로 중단됐다. 동일 실행 파일을 권한 승인 후 `--exact window::window_tabs_test::native_nested_caret_and_f5_block_restore_in_both_formats --nocapture`로 다시 실행해 1건이 통과했다. 해당 테스트는 HWP와 HWPX를 각각 클릭·이동·재열기하고 원본 바이트를 검사한다. 로그는 `build/rhwp-wrap/g125-837175fd-nested-win32.log`와 `build/rhwp-wrap/g125-837175fd-nested-win32-retry.log`에 있다.

DOCX·PDF 가져오기 및 저장 코드는 이 점검에서 수정하지 않았다. 직전 후보의 손실 고지·원본 SHA-256·동시 대상 생성 검사 로그는 `build/rhwp-wrap/g129-2162ff69-*-smoke.log`에 있다. 이 Win32 실행에서는 가져오기 경로를 재실행하지 않았다.
