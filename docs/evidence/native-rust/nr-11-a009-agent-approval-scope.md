# NR-11 A009 내부 Agent 승인 경계 검토

기준은 `8d01ef9b78aa3f4fe85bc84cd37963ef1923d45d`다.

`Jueony::rename_paragraph_style`은 현재 문서 리비전과 저장된 정의 ID를 받는다. 래퍼는 ID 0, 동일·중복 이름, 잠긴 정의, 비정규 저장 레코드와 필드가 있는 문서를 거절한다. 변경은 DocInfo 정의의 로컬 표시 이름에 한정되며 기존 연결은 ID를 계속 참조한다. 수동 Win32 진입점은 G120으로 탭·문서·버전·선택을 고정한다. 이전 양형식 저장·재열기와 Undo 검증은 [A009 Win32 근거](nr-11-a009-style-rename-win32.md)에 있다.

현재 `PendingDocumentEdit`의 앱 내부 제안은 책갈피, 본문 변경·분할 및 단 나누기 경계를 제공한다. 문단 스타일 이름 변경 제안과 승인 적용 변형은 없다. 문단 스타일 조회는 일반 본문의 개별 스타일 ID와 정의 목록·다음 스타일을 제공한다. 이 목록만으로는 표, 머리말, 글상자 및 기타 구조의 참조 소유자를 빠짐없이 표시할 수 없다. G038의 범위 검사는 일반 본문과 DocInfo의 다음 스타일 연결만 증명할 수 있는 파일을 골라 순서를 변경하는 포트 내부에 있다. 그 변경 포트를 이름 승인에 호출하면 사용자 요청과 다른 작업이 된다.

내부 승인 적용에는 읽기 전용 참조 소유 검사부터 필요하다. 좁은 시작 범위는 일반 본문과 다음 스타일 연결을 완전히 열거할 수 있는 문서다. 검토 시 앱이 편집기·탭·리비전·선택 및 정의 ID를 고정하고, 표시 이름 전후와 참조 소유 목록을 함께 표시해야 한다. 승인 직전 다시 검증하고 같은 형식 사본에 적용해 재열기 비교를 통과한 경우 실문서에서 기존 편집 포트를 한 번 실행할 수 있다.

이번 작업은 기준 소스와 기존 Win32 근거를 대조했다. 새 Agent 경계, 실승인, 사본 재열기나 Undo 자동 검사는 실행하지 않았다.

```powershell
git grep -n -e rename_paragraph_style -e 'enum PendingDocumentEdit' 8d01ef9b -- apps/editor-native/src engine/rhwp-wrap/src
git show 8d01ef9b:docs/evidence/native-rust/nr-11-a009-style-rename-win32.md
```
