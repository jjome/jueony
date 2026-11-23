# Windows 인쇄 대상 선택

이 문서는 [인쇄 대상 선택 코드](../src/print_dialog.rs)에 대응한다. 편집기 창에서 Windows 인쇄 속성 시트를 열어 프린터, 드라이버 설정과 쪽 범위를 받는다. [Windows 인쇄 속성 시트](https://learn.microsoft.com/en-us/windows/win32/api/commdlg/ns-commdlg-printdlgexw)

## 자기 계약과 사용 계약

- `select_printer`에는 UI 스레드의 소유 창과 현재 문서의 전체 쪽 수를 넘긴다. 전체 또는 하나의 연속 범위를 지원한다. 적용 또는 취소는 `Ok(None)`이다.
- `PrintSettings::pages`는 0부터 세며 마지막 쪽 다음에서 끝나는 범위를 반환한다. 프린터 이름과 드라이버 설정의 사본을 인쇄 작업 스레드로 옮길 수 있다. 지원하는 프린터는 Windows 속성 시트에서 매수와 한 부씩 인쇄를 설정한다.
- `PrintSettings::open_dc`는 인쇄 작업 스레드에서 새 프린터 DC를 연다. 호출자는 해당 스레드에서 DC를 인쇄 작업보다 오래 유지한다. [GDI 프린터 DC 열기](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-createdcw) · [GDI 큐 전송](print_sink.md)
- `PrintSettings::open_dc_for_composed_sheets`는 이미 여러 쪽을 한 면에 배치하는 작업의 드라이버 설정 사본에 `DM_NUP`과 `DMNUP_ONEUP`을 지정한다. 공개 구조에 해당 필드 공간이 있어야 한다. 원래 장치 설정과 드라이버 전용 바이트는 보존한다. [Windows DEVMODEW](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-devmodew)

## 로컬 IPR

1. 문서 쪽 수로 Windows 속성 시트를 구성한다. 현재 쪽, 선택 영역과 파일로 인쇄 옵션을 끈다.
2. 인쇄 버튼을 선택한 경우 범위를 검증하고, 프린터 이름과 드라이버 전용 바이트를 소유 버퍼에 복사한다. 속성 시트에 할당된 메모리와 임시 DC를 해제한다. [프린터 이름 구조](https://learn.microsoft.com/en-us/windows/win32/api/commdlg/ns-commdlg-devnames)
3. 인쇄 작업 스레드에서는 복사한 프린터 이름과 설정으로 새 DC를 연다. 작업이 끝나면 같은 스레드에서 DC를 해제한다.

Windows 단위 테스트는 합성 대화상자 결과와 실제 전역 메모리 및 메모리 DC로 취소, 오류, 범위, 해제와 스레드 간 설정 전달을 검증한다.
