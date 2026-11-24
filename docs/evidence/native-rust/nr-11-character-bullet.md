# NR-11 A015 저장 문자 글머리표

`rhwp_wrap::Document::body_paragraph_bullet(paragraph)`는 기본 문자 글머리표의 문서 내부 ID를 돌려준다. `set_body_paragraph_bullet(paragraph, Some(id))`는 1부터 시작하는 기존 정의를 적용하고, `None`은 해제한다. 지원 범위는 목록이 없거나 기본 문자 글머리표가 적용된 일반 본문 한 문단이다. 번호가 적용된 문단, 개요, 그림·체크 글머리표, 명시적 번호 다시 시작은 기존 엔진 및 래퍼 제한을 따른다. 새 정의 추가와 Windows 메뉴 연결은 후속 범위다.

고정 Windows GNU 캐시로 래퍼 테스트를 직접 빌드했다. `build/rhwp-wrap/paragraph-bullet-wrapper-tests.exe paragraph_alignment --nocapture`에서 **10건 통과, 0건 실패**. 문자 글머리표의 적용·조회·해제, 같은 값 재적용, 없는 ID 거절, HWP와 HWPX 각각의 저장·재열기, 체크포인트 복원을 확인했다. 두 형식에서 기존 스타일 연결·가운데 정렬·이모지 본문이 유지됐다. 로그는 `build/rhwp-wrap/paragraph-bullet-wrapper.log`다.
