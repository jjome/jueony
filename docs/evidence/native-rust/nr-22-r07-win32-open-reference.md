# NR-22 R07 · 로컬 AI 자료 선택의 열린 HWP/HWPX 우선

기준 `469692cf067bbdbe42857a356ee5a6a39491faee`. 1819 로컬 채팅의 기존 연결 폴더 선택에서 HWP/HWPX를 한 건 고른 경우만 연결한다. 활성 탭의 기존 업무·문서 스탬프와 열린 경로가 일치하면 열린 리비전을 문자열 검색에 제공한다. 그 밖의 조합은 기존 자료 선택 경로를 사용한다. 같은 파일로 판정된 뒤 원본 검증에 실패하면 요청을 중단한다. 열린 문서에 대한 편집이나 디스크 저장은 없다.

선택 시점의 업무 저장소 리비전만 묶는다. 파일을 열었을 때의 업무 리비전을 보관하지 않는다. 사용자가 승인한 폴더·상대 경로에서 파일 ID와 SHA 지문을 읽는 동안 기존 편집기의 파일 바인딩을 읽기 전용으로 대조한다. 기존 파일 바인딩 자체가 파일 ID와 지문을 재검사한다. 검색 결과에서 주소·발췌를 고르고, 기존 목적지 동의와 명시 발췌 승인 뒤 활성 탭, 편집기, 문서 리비전, 업무 범위 및 파일 원본을 다시 확인한 경우에만 전송용 데이터를 만든다. 열린 문서의 검색 결과는 디스크 원본 열기 버튼을 제공하지 않는다. 기존 디스크 검색·원본 확인 경로에는 손대지 않았다.

Windows GNU Rust 1.93.1과 256패치 엔진 `2d33cc40da36477e` 배포 캐시를 사용했다. 새 자료 모듈과 실제 통합 시험 파일을 포함한 소형 하니스는 타입 검사 및 2건 실행에서 통과했다. 양형식에서 HWP/HWPX 저장값 제외, 미저장 인용 승인, 탭 변경·동일 바이트 교체 거절, 저장본·열린 편집기 보존을 확인했다. 열린 뒤 업무 상태를 변경하면 새 조회 리비전으로 새 스냅샷을 얻었으며, 이전 조회 리비전은 거절됐다.

Win32 연결 변경을 독립 `035377f54` 앱 소스에 적용하고 새 모듈과 읽기 전용 배포 라이브러리를 함께 사용해 `rustc --test --emit=metadata`를 실행했다. 종료 코드 0, 오류 0, 경고 30건. 호환 소스 위의 타입 확인이다. 정확 기준 전체 빌드, 실제 1819 HWND·localhost 요청, UI 동의 중 탭/업무 전환은 미검증이다. 대형 링크와 네트워크 호출은 하지 않았다.

- 실행 `build/nr22-r07-win32/r07.exe --nocapture --test-threads=1`. 로그 `test.log` SHA-256 `975C35B4BFA923D766410790850A827E064508455AC6BACC2AACA7EE0524D0AC`.
- Win32 타입 검사 로그 `build/nr22-r07-win32/editor-type.log` SHA-256 `746D64263E662573D6444427E9E33171C531DC523145C2DEFFC1A2B81D206F51`.

    cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --test reference_open_snapshot -- --test-threads=1

## 1819 HWND·localhost 시험 후보

기존 로컬 참고자료 하니스에 `native_local_linked_open_reference_sends_only_the_approved_dirty_revision`을 추가했다. 두 형식에서 활성 연결 파일의 저장값을 미저장 값으로 바꾸고 메뉴 1819의 실제 선택·검토를 구동한다. 성공 경로는 한 개의 승인된 본문 발췌와 정확한 좌표·UTF-8 범위만 localhost JSON에 있는지 대조한다. 다른 업무로 바뀐 승인, 다른 업무에서 저장본만 찾은 뒤 취소, 동의 도중 늦은 리비전 변경은 요청이 시작되지 않아야 한다. 디스크 원본 및 늦은 사용자 편집도 대조한다.

기존 배포 캐시를 읽기 전용 참조하고 `035377f54` 호환 앱 독립 사본에 R07 연결 및 해당 시험을 넣어 라이브러리·앱 테스트를 Windows GNU `rustc --emit=metadata`로 확인했다. 라이브러리와 앱 양쪽에 `native-isolated-desktop-tests,model-loopback-tests`를 적용했다. 종료 코드 0, 앱 오류 0, 경고 42건. 로그 `build/nr22-r07-win32/editor-local-wire-type.log` SHA-256 `01D620EC4EFF1F298FBC495D7CDE2A3CBA8C1514E2DEFB738EEA4D12A7111AAD`. 새 링크와 HWND·localhost 실행은 보류했다.

    cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests native_local_linked_open_reference_sends_only_the_approved_dirty_revision -- --ignored --test-threads=1 --nocapture

## 배치 3 실패 진단과 하니스 수정

통합 제품 `24c6db6423f629e1395b7d0fa7eb2819cc0dea65`의 기존 시험 실행 파일을 폐기 프로필로 재실행했다. 일반 1819 대조 표적은 1건 통과했고, 새 표적은 종료 코드 101 및 드라이버 0/4를 재현했다. 기존 바이너리의 백트레이스 반환 위치는 각 형식의 첫 성공 요청 호출이다. 심볼 추적에서 1819 진입, 로컬 시작 및 모델 선택 함수에 걸린 중단점은 합계 15회로 다섯 번째 모델 선택 진입까지 도달했다. 첫 HWP의 네 호출 뒤 두 번째 형식 첫 호출에서 실패한 순서와 일치한다.

별도 Win32 추적에서 첫 창의 `Window::drop → DestroyWindow → WM_DESTROY → PostQuitMessage`를 관측했다. 두 창을 한 시험 스레드에서 순차 생성하던 하니스가 첫 창의 종료 메시지를 두 번째 모델 선택 모달로 넘긴 것이 원인이다. 제품 모듈은 수정하지 않았다. HWP/HWPX에 각각 `on_test_desktop`으로 새 UI 스레드를 부여하고 기존 시험 필터와 단언을 유지했다.

호환 소스의 수정 시험 메타데이터 검사는 두 기능 플래그를 켜고 오류 0, 경고 42로 다시 통과했다. 수정 바이너리의 링크와 실행은 대기한다.

- `build/nr22-r07-win32/batch3-diagnosis/approved-backtrace.log` SHA-256 `0E7FAF4E4FFF019F0AC016DE1DAEB2A7EAA08299AE5071C67B131346ED420C92`.
- `control.log` SHA-256 `E97CC579164946EABC5AF7EEBE898C4E10BCF41C2EB4F278C1086EE92C1EFD82`.
- `trace-auto.log` SHA-256 `E226A32643E760A5DC52E975B8B54716559324B925D1F62B21692EBEEA9AAB76`.
- `trace-quit.log` SHA-256 `06B0460A071CF0522D5A1A633B418F439B71DBE0A4E48286430207D5A740A011`.
