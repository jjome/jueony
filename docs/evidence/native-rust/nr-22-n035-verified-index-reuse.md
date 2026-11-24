# NR-22 N035 · 원본 재확인 후 동일 바이트 색인 재사용

기준은 47baa048922e73b448acf3af8d35a5b032a16133이다. 전경 검색은 선택 경로의 원본 바이트와 파일 ID를 같은 읽기 핸들에서 얻고 업무 범위를 다시 확인한다. SHA-256이 기존과 같고 파일 ID만 바뀌면 자료 ID와 추출문을 유지하며 인용 세대를 올린다. SHA-256이 달라지면 기존 재추출 경로를 사용한다. 누락·잠금·손상은 계속 기존 인용을 철회한다.

합성 HWP를 같은 바이트의 별도 파일로 교체한 검사에서 선택 경로 두 개만 읽었다. 기존 인용과 원본 바인딩은 거절됐고 새 인용은 같은 추출문 메모리를 참조했다. 변경되지 않은 HWPX 인용은 동일했다. 정상·변경·삭제·읽기 전용 및 경쟁 저장 검사도 통과했다.

공식 엔진 14adbbf83c779371의 패치 255개와 캐시 SHA-256을 대조했다. Windows GNU Rust 1.93.1로 현재 래퍼·라이브러리와 검색창 하니스만 빌드했다.

    build/nr22-n035-reuse-verified-index/n035.exe --skip reference_selection_dialog::office::tests --test-threads=1 --nocapture

12건 통과. 로그 build/nr22-n035-reuse-verified-index/test.log · SHA-256 7A8FFAAF9E84CA1716009765A1D02CD87CAD556A546439FE2AEAA151401BF235.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_native_refresh_withdraws_and_restores_in_selection_order -- --test-threads=1 --nocapture

변경은 전경의 인메모리 HWP/HWPX 색인에 한정된다. 물리 읽기와 해시 검사는 유지되며 영속 본문 캐시·자동 감시·외부 호출·전체 앱 빌드는 범위 밖이다.
