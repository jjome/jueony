# NR-22 N035 · 선택 원본 하나의 재개방과 설정 저장 경쟁

기준은 2ed35d81fa52a1a9eabf9a7c2a52a42aa5cf96b3이다. 업무 저장소는 연결 폴더와 업무 상태를 유지한다. 파일 ID·SHA-256·인용 세대는 검색 세션 범위에 있다. 재개방 때 확인 전의 메타데이터는 출처를 무효화할 비교값으로만 사용할 수 있다. 동일 SHA-256에서 파일 ID가 달라질 수 있으며 최신 원문을 확인하려면 선택 원본을 여전히 읽어야 한다. 이 범위에서 영속 필드나 본문 캐시를 추가하지 않았다.

합성 XLSX나 다른 형식의 별도 설정 없이 선택 HWPX 한 개를 검증했다. 같은 이름과 바이트를 가진 별도 파일로 교체한 뒤 프로필을 다시 열었다. 기존 인용과 초기화되지 않은 색인은 원문을 반환하지 않았다. 업무명 경쟁 저장이 성공하면 이전 저장은 StaleState로 거절됐으며 이전 세션은 파일을 읽지 않았다. 새 세션은 선택 원본에서만 한 번 읽어 동일 SHA-256과 다른 파일 ID를 확인했다. 그 파일을 삭제한 뒤 새 인용도 철회됐다. 승리한 업무 저장 데이터의 바이트는 일치했다. 읽기 전용 및 다른 업무 검사도 함께 실행했다.

공식 준비 엔진 14adbbf83c779371의 패치 255개와 캐시 해시를 대조하고 efac3b33의 래퍼·라이브러리를 재사용했다. 기준까지 관련 두 라이브러리 입력에 변경이 없음을 확인했다. Windows GNU Rust 1.93.1에서 현재 검색창·승인 하니스만 빌드했다.

    build/nr22-n035-single-source-reopen/n035.exe --skip reference_selection_dialog::office::tests --test-threads=1 --nocapture

12건 통과. 로그 build/nr22-n035-single-source-reopen/test.log · SHA-256 593B18CB0160FC0FA8FCD3E2A83AC2FA6ACA88309BAAA3340460827E3868FC3A.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_single_source_reopen_rechecks_metadata_without_overwriting_newer_settings -- --test-threads=1 --nocapture

신규 검사는 프로필 닫기·다시 열기와 경쟁 저장을 재현한다. 실제 자식 프로세스 재시작은 함께 실행한 기존 N035 검사에서 확인했다. 전체 앱 빌드, 새 영속 캐시, 자동 감시와 외부 호출은 미실행이다.
