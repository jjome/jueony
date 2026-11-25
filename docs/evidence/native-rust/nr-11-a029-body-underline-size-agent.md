# NR-11 A029 선택 본문 밑줄·크기

기준 `022f22a9d7a9aa6641ce2ba198ddad9e28ebd3ff`. `docs/17-editor-control-implementation.md`의 글자 모양 목록은 초기 편집기의 계약이다. 네이티브 `1685`는 일반 본문 한 문단의 비어 있지 않은 동일 글자 모양 선택을 대상으로 유지한다. 입력 5·6은 단일 밑줄 적용·해제, S1–S200은 정수 포인트로 지정한 기본 크기다. 기존 굵기, 기울임, 저장 글꼴 선택과 수동 서식 명령은 유지한다.

밑줄은 기존 직접 모양 포트를 호출한다. 복합 밑줄은 기존 포트와 승인 비교 모두에서 거절한다. 크기는 준비 엔진의 `fontSize`를 동일한 본문 서식 트랜잭션으로 호출하는 `rhwp-wrap` 읽기·쓰기 포트를 추가했다. 앱에서는 기존 편집 이력과 보호 정책의 체크포인트를 사용한다. 래퍼 사이의 크기 단위는 1/100pt, 지원 범위는 1–200pt다. 기존 엔진 원본은 수정하지 않았다.

선택과 값은 로컬에 보존하고 모델은 기존 고정 `set_body_selection_format` 슬롯 0만 제안한다. 편집 승인은 전송 동의와 분리한다. 동일 형식의 임시 사본에서 선택 문단의 글자별 크기·밑줄·굵기·기울임·언어별 글꼴과 범위 밖 상태, 내용 및 재열기 레이아웃을 비교한다. 승인 소비 시 탭, 선택, 리비전, 편집 잠금과 원본 파일을 확인한다. 취소선과 글자색은 이 기준의 공개 본문 범위 래퍼에 짝을 이룬 읽기·쓰기 포트가 없다. 렌더링 자료나 스타일 정의 API만으로 직접 글자 모양을 바꾸는 작업은 후속 범위다.

고정 엔진과 기존 오프라인 캐시에서 `build/list-agent/prepare.ps1`, `types.ps1`, `link.ps1`, `run-a029-underline-size.ps1`을 사용한다. Win32 표적은 `window::window_model_agent_test::window_agent_bookmark_test::body_weight_test::native_openai_a029_body_weight`다. 격리 데스크톱, 폐기용 프로필, 합성 HWP·HWPX 및 localhost WinHTTP를 사용한다. 정규 앱 및 R10 타입 검사 종료 0. 로그 경로는 `build/list-agent/A029-UnderlineSize-Win32/run.log`, `A029-UnderlineSize-Menus/run.log`, `A029-UnderlineSize-ManualFont/run.log`, `normal.log`, `r10.log`, `wrapper.log`, `link.log`다.

최종 `prepare.ps1`, `types.ps1`, `link.ps1`, `run-a029-underline-size.ps1` 종료 0. 두 형식에서 밑줄 켜기·끄기와 크기 변경이 각각 통과했다. 각 성공에서 같은 형식 재열기와 한 번의 Undo, 직접 모양, 범위 밖·이웃·원본 보존을 검증했다. 범위 밖 S201, 취소, 셀 이동, 승인 전후 원본 교체 및 승인 소비 시 Win32 모달 잠금에서 편집이 거절됐다. A029 Win32 9.18초, 메뉴 ID·기존 수동 글꼴·로컬 A012/A014 표적 4개도 통과했다. 별도 업무 파일 보호 설정 경합, R10 런타임, 설치 키트, 실제 제공자 및 한글 비교는 미실행이다.
