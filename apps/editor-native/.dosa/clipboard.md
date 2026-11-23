# Windows Unicode 클립보드

## 자기 계약과 사용 계약

창의 Win32 클립보드에서 `CF_UNICODETEXT`를 읽거나 쓴다. 텍스트에는 UTF-16 널 종료와 CRLF 규칙을 적용한다. 복사 결과는 선택이 비어 있거나 실제 전달이 실패한 경우를 구분한다. 붙여넣기의 첫 범위는 단일 문단의 일반 텍스트다. [클립보드 코드](../src/clipboard.rs)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 전송 가능한 문자를 준비한다 | 유효한 UTF-16을 이동 가능한 Windows 전역 메모리에 복사하고 잠금을 해제한다. | `WindowsClipboard::write`, `encode`, `LockedMemory` |
| 복사가 완료된 경우만 잘라내기를 진행한다 | 데이터 전달에 성공하면 Windows가 메모리를 소유한다. 실패 시 문서 쪽이 선택을 유지한다. | `copy_selection`, `SetClipboardData` 호출 |
| 내용을 추정하지 않고 붙여넣는다 | 범위·널 종료·UTF-16을 검사한다. 현재 문단의 변경에서 지원하지 않는 복수 문단은 오류로 돌려준다. | `WindowsClipboard::read`, `decode`, `read_paragraph` |

자동 검증은 가짜 제공자를 사용해 사용자 클립보드를 변경하지 않는다. [SetClipboardData](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setclipboarddata) · [표준 클립보드 형식](https://learn.microsoft.com/en-us/windows/win32/dataxchg/standard-clipboard-formats)
