# NR-22 N035 · 연결 자료 갱신 중 활성 업무 확인

기준은 5555b8574cee96f6f9482ea07419266555b11441이다. [전경 증분 갱신](../../../apps/editor-native/src/reference_native_selection.rs)은 사용자가 선택한 연결 폴더의 각 파일 읽기 직전과 직후 및 결과 반환 전에 업무·채팅 리비전을 확인한다. 읽기 도중 업무가 바뀌면 그 읽기에서 받은 데이터로 색인을 갱신하기 전에 중단한다. 이미 진행 중인 파일 읽기를 강제로 취소하는 기능은 없다.

합성 업무 두 개와 선택 파일 두 개로 실행했다. 첫 파일 변경을 확인하는 읽기 중 별도 저장소 인스턴스에서 업무를 전환하자 총 파일 읽기는 1회였고 다음 파일과 미선택 파일 읽기는 0회였다. 인터럽트된 읽기 전의 두 인용은 내부 색인에 보존됐고, 전환 뒤 미리보기는 추가 읽기 없이 거절됐다. 기존 수정·삭제·공유 잠금, 승인 지문, 취소 후 재검색 검사도 통과했다.

Windows GNU Rust 1.93.1, 고정 통합 라이브러리와 현재 검색·승인 모듈로 실행했다. 기존 캐시 기준과 비교한 색인·랭킹·업무 저장소 제품 소스에 차이가 없었다. n035.exe --test-threads=1 --nocapture에서 8건 통과, 전체 1.04초였다. 실행 로그 build/nr22-n035-active/test.log 의 SHA-256은 5A770DA4C9FB70897DA6CF70C2067ACD2ADB4B486CFFA2BC435254830F4FBCAB 이다. 재현용 정규 필터는 아래와 같다.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr22-n035-active/cargo-target --bin jueony-editor-native linked_refresh_stops_after_a_read_switches_the_active_workspace -- --test-threads=1

각 선택 원본은 SHA 확인을 위해 여전히 읽으며 변경되지 않은 문서의 추출을 재사용한다. 새 타이머·상시 색인·앱 활성화 이벤트 연결이나 실제 ACL 변경, 실제 창, 모델 호출은 이번 범위 밖이다.
