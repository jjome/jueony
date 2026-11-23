# Win32 찾기와 바꾸기 대화상자

## 자기 계약과 사용 계약

`FindDialog`는 소유 창에 Windows의 유니코드 찾기 또는 바꾸기 대화상자를 연다. 찾기에서는 아래와 위 방향을 고를 수 있다. 바꾸기에서는 다음 찾기, 현재 한 건 바꾸기, 모두 바꾸기를 요청할 수 있다. 입력은 대소문자를 구분하는 리터럴 검색으로 전달한다. 입력란은 최대 UTF-16 코드 단위 4,096개를 받으며, 빈 바꿀 문구는 삭제 요청에 사용한다. 윈도우의 기본 대화상자 표시 언어는 운영체제 설정을 따른다. [대화상자 코드](../src/find_dialog.rs) · [Windows FindTextW](https://learn.microsoft.com/en-us/windows/win32/api/commdlg/nf-commdlg-findtextw) · [Windows ReplaceTextW](https://learn.microsoft.com/en-us/windows/win32/api/commdlg/nf-commdlg-replacetextw)

소유 창은 대화상자 하나를 UI 스레드에 보관한다. 메시지 루프는 핸들을 복사한 뒤 `IsDialogMessageW`에 먼저 전달한다. 소유 창의 메시지 처리기는 `notification`이 반환한 명령과 문자열을 사용한다. 닫힘 알림을 받으면 활성 핸들은 즉시 비워진다. 메시지 처리기는 Windows의 알림이 끝날 때까지 대화상자 객체를 유지한다. 대화상자 종류를 바꿀 때는 이전 창의 닫기 결과를 확인한 뒤 새 창을 연다. [Windows 찾기 알림](https://learn.microsoft.com/en-us/windows/win32/dlgbox/findmsgstring)

소유 창은 현재 문서 버전에서 명령을 실행한다. 현재 선택이 찾는 문구와 같을 때만 한 건을 바꾸고, 모두 바꾸기는 현재 버전에 대한 일괄 명령으로 넘긴다. 파일 전환과 모달 입력 중에 이전 문서에서 발생한 명령이 남지 않도록 대화상자를 닫는다. [공개 파사드](jueony.md)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 문서 입력을 유니코드로 받는다 | 초기 문자열을 UTF-16으로 변환하고, 널 종료 버퍼를 대화상자의 전체 수명 동안 보관한다. 두 입력란에 같은 길이 한계를 설정한다. | `FindDialog::open`, `encode_field`, `limit_edit_fields` |
| 운영체제가 알려준 명령을 입력 문자열과 전달한다 | 등록한 메시지 번호와 우리 요청 주소를 확인한다. 실제 입력란 길이와 버퍼 문자열 길이를 비교한 뒤 변환된 찾기 또는 바꾸기 명령을 반환한다. | `FindDialog::notification`, `read_field` |
| 닫힌 대화상자의 상태를 정리한다 | 닫힘 알림부터 핸들을 비활성화한다. 명시적으로 닫을 때는 Windows 창을 먼저 파괴한 뒤 요청 버퍼를 해제한다. | `FindDialog::notification`, `close`, `Drop` |
