# NR-22 N035 · 자료 누락과 검색 취소 후 재검색

기준은 1cd88295e8615f9cf4e2f6f61dec4c8741aaf595다. G011 사전 조사에서 현재 OpenAI·Claude·Gemini·HyperCLOVA의 승인 자료 생성 요청은 사용자 질문과 자료 블록을 구성한다. GenerationRequest에는 모델 선택, 질문, 동의만 있다. 두 종류의 텍스트가 함께 전달되는 지원 경로를 찾지 못해 아래 N035 범위를 검증했다.

[정규 검사](../../../apps/editor-native/src/reference_native_selection.rs)는 연결된 합성 HWP와 HWPX를 검색하고 한 파일을 삭제한 상태에서 다시 검색한다. 남은 인용은 유지되고 삭제된 인용은 거절된다. 선택 없이 검색 세션을 폐기한 뒤 새 세션에서 누락 상태를 확인한다. 같은 경로에 다른 원문을 재추가하면 새 근거가 원래 자료 순서에 나타난다. 취소 전 두 인용은 새 세션에서 거절되며 이전 값은 검색되지 않는다. 업무 저장소 리비전과 변경되지 않은 파일 바이트를 비교했다.

Windows GNU Rust 1.93.1의 고정 통합 라이브러리에 현재 검색·승인 모듈을 연결했다. Windows 표적 하니스 n035.exe --test-threads=1 --nocapture에서 7건 통과했다. 실행 로그 build/nr22-n035-cancel/test.log 의 SHA-256은 A67252983493D5CBEE9504ABE0B5953C7655B469A5BB374BE1D81034E006D8CA 이다.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr22-n035-cancel/cargo-target --bin jueony-editor-native linked_cancelled_search_reopens_with_only_current_sources -- --test-threads=1 --nocapture

취소 동작은 대화상자의 반환 경계에 맞춰 세션 폐기로 재현했다. 실제 창 입력, 전체 앱 재빌드, 모델과 네트워크는 실행하지 않았다. 변경은 테스트와 근거에 한정했다.
