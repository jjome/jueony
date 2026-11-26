# NR-02 R04 쪽 숨기기 문서 포트

기준 `c74befc8a`. 앱의 쪽 숨기기 메뉴와 Agent 승인 흐름은 기존 `Jueony` 조회·적용을 호출한다. 이 경로의 공개 `PageHideFlags`는 여섯 필드·기본값·동등성을 유지한 네이티브 값이 됐다. 어댑터가 이 값을 변환하고 엔진의 쪽 소유 증거를 보관한다. 일반 문서 포트는 증거의 구체 표현에 의존하지 않는다. 문서·쪽·현재 파일 검증과 편집 오류 변환 및 한 단계 Undo 경로는 기존 순서다.

외부 표적 `page_hide_is_bound_to_the_current_page_and_revision`의 합성 시료 생성부터 저장본 재열기까지 앱 공개 API만 사용한다. 쪽·문단 소유 위치, 여섯 플래그, 다른 편집기 및 오래된 개정, 틀린 쪽, 외부 파일 변경, 배치·설정·원본 바이트, Undo/Redo를 확인하는 단언이다. 앱 표적은 기존 `native_page_hide_menu_uses_current_hwpx_page`와 `synthetic_agent_page_hide_requires_current_local_approval`다.

`git diff --check`를 통과했다. 40차 캐시의 래퍼에는 현재 기준과 다른 셀 분할 제품 소스가 있어 같은 기준의 타입 결과로 사용하지 않았다. 41차 링크와 경합하는 빌드 및 기존 EXE 실행은 하지 않았다. 위 단언의 런타임과 현재 후보 타입 검사는 미실행이다.
