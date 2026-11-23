# Windows 인쇄 페이지 배치와 큐 전송

이 문서는 [GDI 인쇄 코드](../src/print_sink.rs)에 대응한다. 호출자가 선택하고 관리하는 프린터 DC에서 래스터 쪽을 배치하고 인쇄 큐에 전송한다. [PDF 래스터 변환](print_raster.md)

## 자기 계약과 사용 계약

- `GdiPrintJob::begin`에는 작업 스레드가 수명과 접근을 관리하는 새 프린터 DC 및 비어 있지 않은 쪽 범위를 넘긴다. `push_page`는 그 범위의 다음 쪽과 위에서부터 이어진 BGRX 줄을 받는다.
- 실제 크기에서는 프린터의 X·Y DPI로 문서 치수를 변환하고 물리 용지 중앙을 기준으로 배치한다. 출력 불가 여백은 잘릴 수 있다. 맞춤은 인쇄 가능 영역에 균일한 물리 배율로 배치한다. 인쇄 가능 영역의 원점은 프린터가 보고한 물리 오프셋을 기준으로 한다.
- 완료 영수증은 범위를 모두 전송하고 `EndDoc`이 성공한 뒤 작업 ID와 전송 쪽 수, 가장자리가 잘린 쪽 수를 반환한다. 이 영수증의 의미는 인쇄 큐 접수다.

## 로컬 IPR

1. 프린터 능력, 용지, 여백과 DPI를 확인하고 `StartDocW`의 작업 ID를 받아 둔다.
2. 한 쪽의 순서와 버퍼 길이를 확인하고 `StartPage`에서 `EndPage`까지 출력한다. 프린터 DC의 클립을 적용하고 작업 뒤 DC 상태를 복원한다.
3. 전체 범위가 준비되면 `EndDoc`을 호출한다. 래스터 오류나 취소 시 호출자가 `cancel`을 사용한다. 페이지 또는 큐 전송 실패 시 내부에서 `AbortDoc`을 시도하고 취소 여부를 확인할 수 없는 경우를 따로 반환한다. 열린 작업은 해제 시에도 취소를 시도한다.

프린터 드라이버를 기다리는 Win32 호출은 작업 스레드에서 실행한다. 검증에는 비대칭 DPI의 합성 배치와 메모리 DC를 사용한다. [프린터 치수와 오프셋](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-getdevicecaps) · [GDI 작업 시작](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-startdocw) · [작업 취소](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-abortdoc)
