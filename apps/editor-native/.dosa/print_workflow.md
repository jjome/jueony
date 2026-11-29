# 선택 쪽의 Windows 인쇄 작업

이 문서는 `apps/editor-native/src/print_workflow.rs`와 대응한다. 확정한 문서 버전의 PDF와 프린터 설정으로 Windows 인쇄 큐에 제출한다. [창 명령](window.md) · [프린터 선택](print_dialog.md)

## 자기 계약과 사용 계약

`start_print_with_options`는 승인한 부분 PDF, 프린터 설정, 쪽 순서와 면당 쪽 수 및 배율을 받는다. **파일 → 인쇄 가능 영역에 맞춰 인쇄**는 한 면에 한 쪽을 비율을 유지해 중앙에 배치한다. `Ctrl+P`는 원래 문서 치수를 사용한다. 2쪽과 4쪽 모아찍기는 선택한 드라이버의 인쇄 가능 영역에 배치한다. 후자는 전송 작업 전용 드라이버 설정으로 운영체제의 중복 모아찍기를 끈다. 작업 스레드는 300 DPI에서 한 쪽의 메모리 래스터를 만들어 바로 GDI에 넘긴다. 완료 결과는 큐 접수이며 원문 쪽 수와 배치한 면 수를 포함한다. [페이지 변환](print_raster.md) · [GDI 인쇄](print_sink.md) · [Windows 드라이버 설정](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-devmodew)

## 로컬 IPR

1. 승인한 연속 범위의 길이로 부분 PDF 내부에서 변환할 0부터 시작하는 범위를 만든다. 작업 스레드에서 프린터 DC를 연다.
2. 첫 래스터가 준비되면 작업을 시작한다. 순서대로 한 쪽씩 배치하고 마지막 쪽에서 배치 면을 닫는다.
3. 페이지 변환이 실패해 작업이 진행 중이면 인쇄 중단을 요청한다. 실패와 중단 확인 불가를 구별하고, 전체 배치 면이 큐에 접수되면 결과를 반환한다.

[작업 구현](../src/print_workflow.rs)

**파일 → 2쪽씩 모아 인쇄 / 4쪽씩 모아 인쇄**가 Windows 인쇄 속성 시트를 연다. 승인한 연속 범위에만 모아찍기를 적용한다. `Ctrl+P`는 기존 한 쪽 인쇄를 연다. 모아찍기는 선택한 드라이버의 실제 용지 방향·인쇄 가능 영역을 기준으로 계산하므로 A4 세로 미리보기와 용지 규격이나 여백이 다를 수 있다. 접수 결과의 면 수는 드라이버의 복사 부수나 양면 설정이 적용되기 전의 배치 면 수다.

WinRT PDF와 실제 Windows GDI 메모리 DC에서 승인한 5쪽만 2쪽 모드 3면 또는 4쪽 모드 2면에 배치하고, 순서·색·마지막 면의 빈 칸·비대칭 DPI와 6mm 간격을 검증했다. `build/rhwp-wrap/gdi-n-up-probe/print.log` SHA-256은 `3a1f88c79805bdd5f46b2560eec44b9d17a797830aa6ce29ab038277817aa650`, 배치 단위 테스트 `layout.log`는 `40d3667cedd9c5e0b4bd53b78b3d254b4f2cb51e55f8cbcc7c924093eeec27bb`다. 메뉴 연결 후 Windows release 앱 전체 136개가 통과한 `build/rhwp-wrap/test-editor-nup-print-command.log` SHA-256은 `46166d00d162cce6b779c3e084b5a09c115d6c0928891667d5c6f0cce90bd467`다. 실제 프린터에 작업을 제출하는 검증은 남아 있다.
