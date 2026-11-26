# NR-18 N014 글상자 문단 간 선택 복원 진입점 조사

기준 `503843d060eed10459c3adc984b7c9e6cae6f574`. 기존 제품에는 본문 Rectangle 글상자의 문단 사이를 선택하거나 그 선택을 다시 열 수 있는 진입점이 없다. 이 조사에서는 코드와 레코드 형식을 유지했다.

- `document_menu.rs`의 메뉴 1522와 `window.rs`의 P 키는 같은 `FileCommand::EditTextBox`로 들어간다. `preview.rs::selected_text_box_for_edit`는 선택된 개체의 버전 및 표시 쪽을 확인한 뒤 공개 `body_object_text`로 문단을 순회하지만 마지막 문단만 `SelectedCaptionEdit`로 넘긴다. `story_dialog.rs::edit_text_box`는 그 문자열을 단일 행 EDIT에 표시한다. 미리보기의 개체 선택도 문서 버전·쪽·개체 주소만 보유한다.
- 공개 `body_object_text` 포트는 같은 개체의 문단 0과 1을 개별로 조회할 수 있다. `rhwp/objects.rs::preview_text_box`의 기존 두 문단 투영은 두 평문 문단과 최상위 Rectangle 조건을 판별한다. 모델 접근은 가능하지만 두 문단을 걸친 실제 Win32 선택의 생성·읽기·복원을 입증하지는 않는다.
- 범용 `inspect_text`는 읽기 전용이지만 선택 추적을 끈다. 기존 `remember_directed_selection`은 정렬된 EDIT 범위와 캐럿의 X 좌표만 비교해서 끝점 방향을 구한다. 같은 X에 놓인 다른 줄, 줄바꿈 경계, 스크롤 밖 끝점에서는 신뢰할 수 없다. 기존의 단일 문단 UTF-16 변환과 `TextBoxView` 레코드에는 문단별 끝점이나 문단 구분자가 없다.

최소 제품 후보는 현재 P와 별개로 선택된 글상자에만 열리는 읽기 전용 두 문단 보기다. 문단 사이의 CRLF는 표시용으로만 쓰고 그 내부 위치는 거절한다. 모델 위치는 각 끝점의 문단 번호와 UTF-8 경계로 역변환해 보조 평면 문자의 surrogate 내부를 거절한다. 활성 탭·버전·정확한 개체 주소·파일 지문·두 문단 지문을 확인하고, 현재의 단일 문단 보기 레코드와 구분하는 계약이 필요하다. 줄과 스크롤을 포함해 방향 있는 끝점을 신뢰할 수 있는 컨트롤 또는 추적 계약이 먼저 확인되어야 한다. 편집·조판 포트는 필요하지 않다.

소스 조회만 실행했다. 정규 제품 경로 없는 시험 전용 창은 추가하지 않았으며 HWP·HWPX HWND 실행, 문단 간 선택 복원과 취소, 태그별 운영 복구 타이머는 미검증이다. `build/n014-cross-paragraph-audit/source-audit.log`에 기준 개정의 위치가 있다.
