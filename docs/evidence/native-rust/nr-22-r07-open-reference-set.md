# NR-22 R07 · 한 열린 문서와 여러 연결 저장 문서

기준 `2b1a3c45951aaad8b3a9808c32ff56262daa3f55`. 연결 폴더에서 명시 선택한 HWP/HWPX에 같은 업무의 미저장 활성 탭 한 건이 포함되면, 기존 네이티브 파일 선택 상한 64건 안에서 나머지 자료를 기존 디스크 작업자에 전달한다. 미저장 탭과 디스크의 색인과 출처 ID는 별개다. 동일한 문자열은 원래 파일 선택 순서로 표시한다. 열린 자료의 결과는 실제 선택 위치에 끼워 넣으며, 앞선 닫힌 자료가 검색 결과를 내지 않은 경우에도 순서를 유지한다. 결과 목록은 기존 상한인 64건으로 자른다.

게시 및 미리보기 시 열린 탭·리비전·업무·파일 ID·SHA를 재확인하고, 다른 파일에 미저장 변경이 있거나 선택 경로가 다른 탭에 함께 열려 있으면 중단한다. 디스크 작업자가 보유한 파일 ID와 열린 원본 ID가 동일하면 별칭도 거절한다. 승인은 기존 열린 인용 또는 선택한 저장 원본 하나에만 묶인다. 저장 인용 승인 직후 열린 탭 증명과 선택 파일 ID·지문을 모두 재확인한다. 선택 목록에 연결 자료를 자동 추가하지 않으며 질문 순위, 자동 갱신, 편집 종류와 목적지는 확장하지 않았다.

기존 두 자료 Win32 하니스에 세 자료 변형을 추가했다. HWP가 열린 중간 행이고 앞뒤에 닫힌 HWPX가 있다. 같은 문자열의 세 결과와 각각의 바이트 범위를 순서대로 확인하고, 각 행을 따로 승인해 localhost 요청의 정확한 단일 출처를 검증한다. 선택한 닫힌 파일의 동일 바이트 교체 및 동의 중 활성 문서 리비전 변경은 접속 0건을 기대한다. 세 원본의 바이트를 대조한다.

이번 후보는 `git diff --check`만 통과했다. 지정된 빌드 순번을 위해 새 메타데이터 검사·시험 링크·HWND/localhost 실행은 시작하지 않았다. 선행 두 자료 및 단일 OpenAI의 실행은 이번 세 자료 후보의 통과로 세지 않는다.

    cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests native_local_open_reference_set_keeps_three_tied_sources_in_selection_order -- --ignored --test-threads=1 --nocapture

기존 대조 필터는 `native_local_open_reference_pair_keeps_selected_source_through_approval` 및 `native_openai_reference_uses_only_the_approved_open_tab_excerpt`다.
