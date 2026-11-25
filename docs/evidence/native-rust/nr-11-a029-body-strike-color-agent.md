# NR-11 A029 선택 본문 취소선·글자색

기준 `94f1ba07ae7f739fabc394f7897e7a0f8eda83c4`. 고정 엔진의 `CharShape`와 `apply_char_format_native`가 `strikethrough`와 `textColor`를 지원한다. 기존 사용자 메뉴 `1685`에서 7·8로 단일 검정 실선 취소선을 적용·해제하고 `#RRGGBB`로 글자색을 지정한다. 한 문단의 동일 글자 모양을 공유하는 일반 본문 선택에 적용한다. 복합·색상 취소선, 지원 밖 HWP 취소선 플래그, 예약 상위 색 바이트, 셀·특수 영역, 혼합 모양은 지원 범위 밖이다.

`rhwp-wrap`은 기존 네이티브 편집 호출을 재사용하고 선택 문자의 전체 모델 모양을 대조한다. 범위 밖 문자는 원래 모양 ID를 유지해야 한다. rhwp 원본이나 원시 레코드를 수동으로 바꾸지 않는다. 상위 계층은 기존 단회 승인, 같은 형식 사본·재열기 사전검증, 잠금과 원본 확인, 일반 편집 이력을 재사용한다. 본문·주소·지정 속성과 값은 로컬이고 모델에는 고정 도구 슬롯 0만 보낸다.

고정 엔진과 기존 오프라인 캐시의 `build/list-agent/prepare.ps1`, `types.ps1`, `link.ps1`, `run-a029-strike-color.ps1`을 사용한다. 표적은 `window::window_model_agent_test::window_agent_bookmark_test::body_weight_test::native_openai_a029_body_weight`다. 원시 로그는 `build/list-agent/A029-StrikeColor-Win32/run.log`, `A029-StrikeColor-Menus/run.log`, `A029-StrikeColor-ManualFont/run.log`, `normal.log`, `r10.log`, `wrapper.log`, `link.log`에 남긴다. 일반 앱 및 R10 타입 검사는 종료 0이다.

준비 매니페스트는 엔진 `2d33cc40da36477e`, 256패치를 기록한다. 최종 `prepare.ps1`, `types.ps1`, `link.ps1`, `run-a029-strike-color.ps1` 종료 0. Win32 12.65초에 두 형식에서 단일 취소선 적용·해제 및 비대칭 RGB 색을 각각 적용했다. 저장 재열기와 한 번의 Undo, 한국어 글꼴을 포함한 일곱 슬롯과 선언 목록, 기존 스타일 링크, 선택 밖과 이웃, 원본 바이트를 확인했다. 잘못된 RGB, 모의 모델의 추가 값, 셀 전환, 승인 뒤 원본 교체와 모달 잠금에서 편집을 거절했다. 메뉴·기존 수동 글꼴 및 로컬 A012/A014 회귀도 통과했다. 최초 하니스에서 취소선 해제의 레이블 검증 분류를 수정했으며 재실행 결과를 기록했다. 별도의 복합 취소선 실파일 표적, 정규 설치, R10 런타임, 실제 공급자 및 한글 앱 비교는 미실행이다.
