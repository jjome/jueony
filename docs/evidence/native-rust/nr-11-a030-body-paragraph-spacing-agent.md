# NR-11 A030 본문 문단 간격과 첫 줄 위치

기준 `4ef8526d00b02b5d79b5150e8cd9a8502eee7237`. 기존 Win32 메뉴 `1686`에서 `5 8`은 문단 앞 8pt, `6 9`는 문단 뒤 9pt, `7 10`은 첫 줄 들여쓰기 10pt, `7 -3`은 내어쓰기 3pt다. `4`는 기존대로 문단 뒤 6pt를 지정한다. 일반 본문 한 문단의 캐럿을 대상으로 하고, 기존 정렬 입력 `1`–`3`도 유지한다.

입력 단위는 정수 pt로 기존 수동 증감과 같다. 공통 측정 한계 999pt를 적용한다. 간격은 0–999pt이고 첫 줄 위치는 수동 포트와 같은 −999–999pt다. 서식의 각 항목은 1pt당 200 단위로 변환해 기존 `Jueony::set_paragraph_geometry`에 전달한다. 사용자가 입력한 값과 문단은 로컬 승인 객체에만 있고, 전송 동의 뒤 기존 고정 지시와 슬롯 0 계약을 사용한다. 별도 편집 확인창에 대상 및 변경 전후 값이 표시된다.

좌우 여백은 [G021 수동 키](nr-11-g021-paragraph-measure-shortcuts.md)에서 같은 공개 편집 포트와 0–999pt의 양형식 검증 근거가 있으므로 별도 Agent 옵션으로 연결할 수 있다. 줄 간격은 엔진 내부의 검증용 정의에 나타나지만 현 공개 래퍼·앱에는 읽기 및 편집 포트가 없다. keep 속성도 기관 스타일 정의 미리보기에서만 검사하며 본문 편집 포트가 없다. 두 속성은 타입, 지원 모드·범위, 양형식 레이아웃과 재열기의 래퍼 검증이 선행되어야 한다.

## 실행 근거

- `pwsh -NoProfile -File build/a030-spacing-4ef8526d/build.ps1`은 기존 오프라인 Rust 1.93.1, 엔진 캐시와 현재 래퍼 소스로 Win32 합성 하니스를 빌드했다. 종료 코드 0. `build.log` SHA-256 `876924953d86d4ce4f1cad0bb381dc5a6eaf993d2208b8e41c67fed68514b69e`.
- `pwsh -NoProfile -File build/a030-spacing-4ef8526d/test.ps1`은 별도 데스크톱, 폐기 프로필, localhost에서 `harness.exe --exact window::window_model_agent_test::window_agent_bookmark_test::body_paragraph_format_test::native_openai_a030_body_paragraph_format --ignored --nocapture --test-threads=1`을 실행했다. 종료 코드 0, 표적 1개 통과, HWP·HWPX 각 22개 시나리오. `test.log` SHA-256 `41785069c12ae1a97a935673928297a5d4c7f79c7b8ff14549345f7df0fa50de`.
- 네 가지 신규 입력, 기존 6pt·정렬의 승인 흐름, 실제 화면 모델과 재열기 후 텍스트 런 배치의 일치 및 Undo의 배치 복원을 확인했다. 서식이 바뀐 문단의 직접 글자 서식, 이웃 문단 내용·기하·정렬, 원본 바이트를 대조했다. 음수 간격·초과 값·추가 인수, 입력·전송·편집 취소, 승인 후 TSF 쓰기 잠금도 확인했다. 실제 공급자, 정규 설치판 및 전체 테스트는 미실행이다.
