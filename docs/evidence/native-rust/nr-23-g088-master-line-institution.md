# NR-23/G088 바탕쪽 기관 값의 명시적 로컬 실행

기준 `bfb7ac26a5550ec43ea66481f374676889990f22`. [레거시 구역 반복 작업](../../64-section-repeat-work.md)은 `{{기관}}`을 예로 든다. 네이티브 본문 템플릿은 `${name}`과 ASCII 식별자를 사용한다. 스키마 24 바탕쪽 치환의 `after`는 고정 문자열이고, 일반 저장 유효성 검사와 재생은 변수 맵이 비어 있어야 한다. 이 경계를 유지한다.

한 줄 바탕쪽 치환의 바꿀 문구를 기록할 때 `{{기관}}`을 정확히 한 번 넣는다. 원본과 같은 문구·서식·구역·형식의 편집 문서에서 업무 매크로 창의 ‘바탕쪽 기관 값으로 실행’을 명시적으로 선택한다. 해당 실행이 두 리터럴 사이의 기관 값 하나에 한해 기존 템플릿 렌더러를 호출한다. 빈값·공백만 있는 값, 제어 문자와 Unicode 줄 구분자, 중첩 표식, 4,000자 초과 값 또는 최종 문구를 거절한다. 입력값을 문구 검토에 표시하고, 별도 승인 뒤 기존 바탕쪽 포트와 동일 형식 재열기·4쪽 단위 조판 대조를 적용한다.

스키마나 저장된 레시피는 변경하지 않는다. 일반 고정 재생의 중괄호는 종전대로 문자 그대로 사용한다. 값이 들어간 결과는 현재 문서의 편집뿐이며 레시피 게시와 모델 호출 경로에 연결하지 않는다. 입력과 승인 사이에는 캐럿·문서 버전·형식·탭·업무·레시피 및 파일과 쓰기 권한을 기존 경계에서 검사한다.

## 검사

현재 래퍼·앱을 기존 256패치 오프라인 아카이브와 Windows GNU rustc 1.93.1로 컴파일했다. #17 통합 링크 완료를 확인한 뒤 가용 3,955,952 KiB와 경쟁 컴파일·링크 0개에서 단일 스레드로 링크했다. 하니스 SHA256 `bdc09288697add0b765f136d2a4af674c61b6bda4a0a043547eb2d27bb1f1998`.

아래 네 표적을 각각 `editor-master-variable-tests.exe --exact <표적> --include-ignored --test-threads=1 --nocapture`로 실행했고 모두 통과했다. 로그는 `build/rhwp-wrap/nr23-g088-columns/master-variable-<함수>.log`에 있다.

- `window::window_form_copy_test::master_line_institution_slot_is_local_and_preserves_fixed_recording` (2.74초). HWP·HWPX 고정 기록을 기존 포트로 작성한 뒤 일반 미리보기에서 토큰이 리터럴임을 확인했다. 빈값·공백·제어 문자·두 가지 중첩 표식·초과 길이·형식 불일치 거절, 실제 값 미리보기와 승인 취소·늦은 폴더 보호, 같은 형식 재열기, 이웃 조판과 원본·레시피 바이트 보존 및 한 번의 Undo를 확인했다. 다른 형식은 도메인 표적으로 검사했다.
- `window::window_form_copy_test::master_line_macro_replaces_existing_text_and_publishes_atomically` (5.89초). 기존 고정 치환 회귀.
- `window::window_form_copy_test::native_business_form_menu_saves_only_approved_new_paths` (6.19초). 기존 양식 값·승인·경로 보호 회귀.
- `window::window_model_agent_test::manual_macro_model_test::g088_model_master_line_replays_and_publishes_atomically` (11.95초). 기존 AI 고정 치환의 격리 localhost 회귀.

전체 테스트, 정규 설치본, 실제 공급자는 미검증이다.

## 모달 배치 보완

후속 기준 `866c4db5db58f793be897beb766543a5f7041e35`. 매크로 모달을 기존 383×699 대화상자 단위로 복원했다. 스크롤되는 저장 정의 목록을 145에서 122 단위 높이로 줄이고 기관 값 버튼을 목록 바로 아래에 둔다. 버튼은 목록 다음 탭 순서에 있고, 템플릿 입력과 상태 문구를 가리지 않는다. 편집·기록 포트는 이 보완에서 변경하지 않았다.

격리 표적은 실제 목록·입력·상태·버튼 HWND의 좌표를 대조하고 버튼 글꼴로 한국어 문구의 너비를 잰다. 목록에서 탭 순서로 버튼에 도달한 뒤 컨트롤 클릭으로 기존 기관 값 입력을 실행한다.

#17의 b9bb83ed7 격리 실행 파일 생성과 경쟁 컴파일·링크 0개를 확인한 뒤, 가용 4,632,556 KiB에서 기존 래퍼·앱 라이브러리 캐시로 하니스를 한 번 링크했다. 하니스 SHA256 `f8f80b23035a827be28b9196baf580712f064b04512b84df3e3a118a11f3da54`.

`editor-master-variable-layout-tests.exe --exact window::window_form_copy_test::<함수> --include-ignored --test-threads=1 --nocapture`로 아래 세 표적을 실행했고 모두 통과했다. 로그는 `build/rhwp-wrap/nr23-g088-columns/master-variable-layout-<함수>.log`에 있다.

- `master_line_institution_slot_is_local_and_preserves_fixed_recording` (2.97초). 실제 HWND 경계와 겹침, 실제 글꼴로 한국어 버튼 문구와 여백이 폭에 들어오는지, 목록 다음 탭 이동과 컨트롤 클릭을 확인했다. 같은 실행으로 HWP·HWPX 승인, 재열기, Undo 및 레시피 보존도 확인했다.
- `native_business_form_menu_saves_only_approved_new_paths` (7.98초). 기존 목록에서 양식 기능 접근과 저장 회귀.
- `master_line_macro_replaces_existing_text_and_publishes_atomically` (6.56초). 기존 고정 바탕쪽 기록·재생 접근 및 적용 회귀.

격리 환경의 기본 글꼴·배율을 검증했다. 별도 DPI·모니터 배치와 정규 설치본은 검증하지 않았다.
