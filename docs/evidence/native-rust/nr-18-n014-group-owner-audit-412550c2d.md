# NR-18 N014 최상위 그룹의 자식 글상자 소유권 조사

기준 `412550c2da1d34b385312943b487854b8632d262`. 현재 제품의 공개 앱 계약에서는 그룹의 자식 Rectangle을 저장 문서의 읽기 전용 메뉴 1838에 안전하게 연결할 근거가 부족하다.

- 준비 엔진의 모델 `GroupShape.children`과 렌더 `GroupNode`는 공개다. 그러나 `GroupNode`와 그룹 아래의 `RectangleNode`에는 본문 그룹의 구역·문단·컨트롤 주소가 들어간다. 레이아웃 `shape_layout.rs`의 자식 순회는 자식 인덱스를 주소에 포함하지 않는다. 그룹 하위 좌표는 그룹 원점과 합성 변환을 적용해 생성되므로, 같은 그룹 주소나 같은 텍스트·좌표만으로 두 노드가 같은 소유자임을 판정할 수 없다.
- 래퍼의 `BodyObjectAddress`와 `PageTextBox`는 직속 개체만 표현한다. `body_objects`는 최상위 Group을 식별할 수 있지만, 공개 `body_text_box_text`의 주소에는 자식 경로가 없다. `collect_preview`는 Group 아래에서 hit clip을 닫고 `preview_text_box`는 본문 주소의 실제 모델 개체가 Rectangle일 때만 활성화한다.
- 기존 `grouped-textbox.hwpx` 시료에는 Rectangle이 두 개다. 현행 양형식 회귀 소스는 렌더 글자가 보여도 그룹 자식을 직속 글상자로 선택할 수 없음을 검사한다. 준비 엔진의 공개 `group_shapes_native`는 개체 두 개 이상을 요구한다. 단일 자식 그룹이 HWP·HWPX 양쪽 저장 후 그대로 남고, 모델의 유일 자식 및 화면의 유일한 직접 Rectangle이 같은 페이지에서 완전히 보이는지는 이 시료와 생성 포트로 확인할 수 없다.

재착수 조건은 한 자식의 모델/렌더 일대일 관계가 양형식 재열기에서도 유지되는 합성 시료다. 그 뒤 직속 선택과 구분되는 그룹 주소·자식 경로를 래퍼에서 노출하고, 페이지 배치·변환·겹침·잠금과 두 문단을 재검증해야 한다. 기존 파일 지문은 저장본을 묶을 수 있지만 자식 경로를 대신할 수 없다.

이번 실행은 `git grep`, 준비 엔진 소스 및 합성 시료 구조 읽기, `git diff --cached --check`로 한정했다. 원시 위치 로그는 `build/n014-group-owner-audit/source-audit.log`에 있다. 코드는 유지했다. 새 Windows 빌드와 양형식 HWND 저장·재열기, 취소, 기존 P/1838 회귀는 미실행이다.
