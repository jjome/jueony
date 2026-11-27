# NR-23 R11 · 브라우저 v1 단일 본문 치환 이관 감사

네이티브 기준 `212e694ba9f5c4052591ee544cd1bb8be590375d`. 브라우저 v1 소스는 로컬 커밋 `e08edccb3`의 `apps/editor/src/modules/automation/public/contracts.ts`, `domain/commands.ts`, `apps/editor/src/modules/document/domain/control-operations.ts`를 대조했다. 거절 회귀 `407804e26fe404541c4cf03c1c83845c189e3f90`를 별도 ref에 보존했다.

- `replace_body_text`는 `target/start/count/text`를 갖는다. `target`은 저장된 앵커 키다. 재생 시 원래 문단 전체와 정확히 같은 편집 가능 문단을 현재 문서에서 찾아 **유일한 경우만** 재바인딩한다. 키의 구역·문단 숫자를 새 문서의 고정 주소로 쓸 수 없다. `Array.from`으로 세는 범위는 문단을 확정한 뒤에만 네이티브 UTF-8 바이트 범위로 옮길 수 있다. 레거시 변수의 치환 규칙도 별도다.
- 네이티브의 `DocumentMacro::preview_recorded_body`는 이미 확정된 네이티브 문단 주소·바이트 범위·전체 문단을 대조한다. `MacroStore::preview_definition_export`에는 실행 대상 문서가 없고, 가져오는 `needle_template/replacement_template`는 고정 주소나 전체 문단 앵커를 저장하지 않는다. 이 정의로 바꾸면 유일한 문단을 찾는 원래 계약과 정확한 범위를 잃는다.
- 브라우저 `CommandTemplate`에는 업무 소유자가 없다. `CommandMacro`에는 문자열 `workspaceId`가 있으나, 네이티브의 `workspaces/legacy_import.rs::convert`는 가져오는 동안에만 문자열 ID를 새 네이티브 ID에 대응시킨다. 반환하는 `WorkspaceState`에는 그 대응이 남지 않는다. 기존 미리보기의 대상 업무 선택, 업무 이름 또는 번호의 일치는 브라우저 매크로의 원래 소유권을 증명하지 않는다.

현재 입구에는 단일 치환을 자동 변환할 충분한 정보가 없다. 연결하려면 검증된 레거시 업무 매핑과 활성 문서에서 유일한 앵커를 다시 확인하는 별도 가져오기 계약이 필요하다. 기존 v1 및 알 수 없는·혼합 명령의 처리, 원본 JSON과 Undo 경계는 그대로다. 새 코드나 시험을 추가하지 않았다. `git diff --check`를 실행했고 Cargo·링크·HWND·외부 clone은 수행하지 않았다.
