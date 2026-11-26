# NR-22 R07 · 하나의 열린 clean 탭을 포함한 연결 자료 선택

기준 `ff812573d3b6a96bac2ac266e7f66f6feb5811e6`. 기존 활성 dirty 탭 한 건과 나머지 연결 저장 자료의 검색에서, 비활성 clean 탭 하나가 명시 선택된 저장 자료와 같은 경우를 허용한다. clean 탭의 업무·문서 스탬프와 정규 경로를 확인하고, 승인된 연결 파일의 읽기 핸들을 유지하면서 탭의 저장 기준 파일 ID·지문과 현재 파일을 대조한다. 이 탭은 기존 디스크 작업자 출처이며 탭 메모리나 커서 값을 인용하지 않는다.

다른 dirty 파일 탭, 활성 파일을 연 중복 탭, 둘 이상의 선택된 clean 탭 및 다른 업무의 clean 탭은 계속 거절한다. 검색 게시 전 파일 ID를 대조해 활성/저장 또는 저장/저장 별칭을 거절한다. 승인 후에는 선택한 한 원본의 기존 파일 ID/지문 확인과 활성 리비전 확인이 적용된다. 정상적인 단일 요청 및 지정된 기존 공급자 범위는 유지된다.

격리 Win32 표적 `native_local_reference_set_with_one_clean_parked_tab_uses_saved_source`를 추가했다. 같은 업무의 활성 dirty HWP, 열린 clean HWPX, 닫힌 HWPX에 대해 각 행을 승인해 하나의 좌표와 발췌만 합성 localhost에 들어가도록 단언한다. clean 탭에 대응하는 파일과 닫힌 파일을 각각 동일 바이트의 새 파일로 교체하거나 동의 중 활성 리비전을 바꾸는 사례에 무전송과 원본 보존 단언을 사용한다.

`git diff --cached --check`를 실행했다. 신규 Rust 타입 검사·링크·Win32·localhost 실행은 지시에 따라 진행하지 않았다. 실제 모델, 사용자 프로필 및 키는 사용하지 않았다.

    cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests native_local_reference_set_with_one_clean_parked_tab_uses_saved_source -- --ignored --test-threads=1 --nocapture
