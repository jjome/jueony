# G111 네이티브 보기와 집중 모드의 복원 범위

기준은 `dfd638bd4cb99c1fdc50166babe817dddc436cce`이다. 합성 프로필에 두 업무를 만들고, 동일한 HWP·HWPX 쌍을 각 업무에서 열어 네 가지 보기 모드를 기록한다. 첫 업무는 폭 맞춤과 175%, 둘째 업무는 85%와 실제 크기를 사용한다.

시작 보기의 초기값은 쪽 맞춤이다. 문서별 보기 저장 뒤에도 전역 시작 값은 비어 있다. 시작 보기 저장 메뉴를 실행해야 전역 값이 실제 크기로 바뀐다. 집중 모드와 이전 채팅 패널 표시 여부는 프로필에 기록된다. 새 창은 전역 값을 먼저 사용하고 문서를 열 때 업무와 경로별 값을 복원한다. 합성 프로필의 패널 보기 파일만 제거하면 숨김 기본값으로 돌아오며 시작 전역 값과 현재 문서 배율은 유지된다.

집중 모드와 표시 모드에서 같은 문서를 실제 PDF로 게시해 결과 바이트와 문서 원본을 대조한다. 폴더 창 구분선과 채팅 너비 동작을 변경하지 않았으며 새 테스트는 채팅 너비 파일이 생성되지 않는지도 확인한다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g111/target --features native-isolated-desktop-tests --bin jueony-editor-native native_document_focus_view -- --nocapture
```

검증 로그는 `build/g111/focus.log`, 준비 엔진은 `build/g111/engine.log`다. 합성 프로필과 `TEMP` 및 `TMP`는 작업트리에 격리했다. 독립 한글 리본과 스타일 창 및 실제 운영 프로필은 검증 범위 밖이다.

Windows GNU 오프라인 실행에서 집중 보기 필터 3건이 통과했다. 격리 Win32 시나리오 2건과 재시작 프로브가 포함된다. HWP와 HWPX의 집중·패널 표시 상태에서 각각 게시한 PDF 바이트가 일치했다. 출력 로그의 D2Coding 대체 글꼴 경고는 두 상태에 공통이며 글꼴 충실도는 별도로 검증하지 않았다. 제품 코드 변경은 필요하지 않았다.
