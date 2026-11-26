# NR-22 R07 · 공식 OpenAI의 열린 연결 참고 자료

기준 `a239c796ead2779793f9af41c68e4dbcae9ce6e1`. 기존 1819 로컬 경로의 활성 탭 선택과 인용 승인 소비를 공용화했다. 일반 참고 자료 요청에서 현재 업무의 유효 공급자가 OpenAI Responses이면, 같은 업무의 연결 폴더에서 명시 선택한 단일 HWP/HWPX만 활성 편집기와 대조한다. 승인 후 탭·편집기·문서 리비전·업무 범위·정규 파일 ID와 지문을 다시 확인한다. 열린 자료를 선택한 경우 검색 전 채팅 설정 스냅샷으로 기존 전송 확인을 수행한다.

다른 공급자와 인용 편집은 기존 선택 경로를 사용한다. 여러 연결 자료, 디스크 자료 및 임시 첨부의 승인 타입과 전송 정책에는 변경이 없다. 합성 HWPX의 기존 Win32 참고 자료 구동기와 OpenAI localhost 어댑터로 승인된 미저장 발췌 한 개, 정확한 주소와 바이트 범위, user 메시지와 도구 미선언, 원본 보존을 확인하는 표적을 추가했다.

256패치 공식 배포 캐시를 읽기 전용 재사용했다. 이전 R07 호환 소스 검사 사본에 이번 변경을 적용해 `native-isolated-desktop-tests,model-loopback-tests`로 Windows GNU `rustc --emit=metadata`를 확인했다. 종료 0, 오류 0, 경고 42. 로그 `build/nr22-r07-win32/editor-openai-reference-type.log` SHA-256 `01D620EC4EFF1F298FBC495D7CDE2A3CBA8C1514E2DEFB738EEA4D12A7111AAD`. 정확 기준의 HWND와 localhost 표적은 새 대형 링크를 시작하지 않아 미실행이다. 운영 계정과 외부 네트워크는 사용하지 않았다.

    cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests native_openai_reference_uses_only_the_approved_open_tab_excerpt -- --ignored --test-threads=1 --nocapture
