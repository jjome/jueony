# Windows Text Services Framework 어댑터

## 자기 계약과 사용 계약

UI 스레드에서 Windows TSF를 활성화하고 문서 관리자와 편집 컨텍스트를 소유한다. 컨텍스트는 `ITextStoreACP`와 조합 콜백을 통해 현재 입력 위치의 문단을 읽거나 변경한다. 버전과 본문·셀 위치를 전달하는 `TextSnapshot`을 받으며 기존 본문 호출의 `ParagraphSnapshot`도 지원한다. 창은 `TSF_UPDATE_MESSAGE`를 처리하고 현재 버전에서 승인된 변경을 반영한다. 실제 셀 편집과 표시의 연결은 창이 담당한다. [TSF 어댑터](../src/tsf.rs) · [UTF-16 투영](text_store.md)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| Windows에 텍스트 서비스를 연결한다 | UI 스레드의 COM STA에서 매니저를 활성화한다. 문서 컨텍스트에 저장소와 조합 콜백을 연결하고, 편집 창에 문서 관리자 포커스를 연결한다. 종료 시 이전 연결을 복원한다. | `TsfSession::new`, `associate_focus`, `Drop` |
| 키와 선택 처리를 조정한다 | 키를 Win32 번역하기 전에 TSF가 처리할 수 있는지 묻는다. 잠금이 있어야 텍스트와 선택에 접근한다. | `route_key`, `ITextStoreACP_Impl` |
| 조합을 한번 승인한다 | TSF 잠금 중에는 투영을 변경한다. 조합이 끝난 뒤 같은 버전과 입력 위치에만 변경을 제안한다. 위치를 지정한 미리보기도 같은 검사를 한다. | `ITfContextOwnerCompositionSink_Impl`, `take_pending_edit_at`, `appended_preedit_at` |
| 실행 결과로 투영을 갱신한다 | 현재 문자열로 재동기화한다. 입력 위치나 문서 버전이 바뀌면 이전 캐럿 사각형을 폐기한다. 잠금 밖에서 변경 알림과 보류 잠금을 처리한다. | `synchronize`, `flush_callbacks` |
| 표시 위치를 조회한다 | 그린 쪽의 UTF-16 위치와 화면 사각형만 보관한다. 요청 범위가 현재 화면 밖이면 빈 사각형과 잘림 상태를 반환한다. 표시 위치가 아직 없으면 레이아웃 없음으로 응답한다. | `update_geometry`, `GetTextExt` |

Windows TSF 컨텍스트 연결, COM 잠금의 재진입, 조합 중 상태, 문단과 버전의 검사를 실행한다. 창은 화면에서 문단을 바꾸면 TSF 입력 범위를 갱신한다. Microsoft 한국어 IME의 실제 조합과 DirectWrite 적중 검사 좌표는 별도 검증한다. [TSF 잠금 규약](https://learn.microsoft.com/en-us/windows/win32/api/textstor/nf-textstor-itextstoreacp-requestlock) · [조합 콜백](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nn-msctf-itfcontextownercompositionsink)
