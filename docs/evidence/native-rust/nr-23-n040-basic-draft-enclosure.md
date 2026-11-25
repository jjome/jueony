# NR-23 N040 기본 공문 초안 붙임 제목

기준 커밋은 `2498296348cddb684429885424125ed6d8eaf4b4`이다. MacroLibrary의 연습용 기본 공문 초안에서 기존 `title`, `recipient`, `request`에 선택적으로 `enclosure=붙임 제목` 한 줄을 입력한다. 제목은 UTF-16 코드 단위 160개까지 허용하며 제어 문자와 Unicode 줄·문단 구분자를 거절한다. 생략하거나 공백만 입력하면 기존 공문 본문과 같다. 붙임 값은 문서에 표시하는 일반 텍스트로 사용한다. 파일 열기, 첨부, 전송 경로와 업무 정의 형식의 변경은 없다. 계획·결과 초안의 템플릿과 허용 변수는 그대로다.

기존 `BasicDraft::preview`와 `DocumentMacro`가 만든 본문을 검토 창에서 표시하고 같은 `FormReview`를 승인 후 HWPX 새 대상에 게시한다. 기존 경로를 덮어쓰지 않는 저장 계약과 연습용 표시를 재사용한다.

Windows GNU 기준으로 기존 오프라인 엔진 아카이브에 기준 래퍼를 컴파일한 뒤 라이브러리 테스트, 제품 라이브러리, Win32 앱 테스트 타깃의 `rustc --emit=metadata` 검사를 통과했다. 작업트리의 `build/rhwp-wrap/nr23-n040-letter-enclosure`에서 `wrapper.ps1`, `check.ps1`, `lib-metadata.ps1`, `bin-metadata.ps1` 순으로 재현할 수 있으며 각 동명 로그를 보관했다. 처음에는 이전 표적의 래퍼를 재사용해 기준의 신규 API가 없어 실패했고, 기준 소스에서 래퍼를 다시 컴파일한 후 통과했다.

`business_form::tests::official_letter_enclosure_is_optional_and_saved_as_reviewed_text`에 생략·공백, UTF-16 제한·제어 문자·리터럴 Unicode, 검토 취소, 기존 대상 보호, 승인된 HWPX 재열기와 연습용 표시 검사를 추가했다. 대형 링크 제한에 따라 이번 검수에서 실행한 범위는 타입 검사까지다. 새 회귀의 런타임 실행과 실제 Win32 모달·저장 창 검수는 남아 있다.
