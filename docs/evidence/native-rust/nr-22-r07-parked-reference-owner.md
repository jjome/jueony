# NR-22 R07 · 비활성 미저장 탭의 출처 소유권

기준 `6c5bb4cdea3fc75b03aeebc574909e01a8ee0464`. 열린 참고 자료의 소유권을 문서 열기/탭 게시 시점의 프로필·업무·탭 ID·편집기 인스턴스·문서 ID에 묶었다. 탭이 닫히거나 탭 세션이 다시 만들어지면 소유 기록을 제거한다. 업무 저장소 리비전은 기존과 같이 개별 검색·승인 요청에만 고정한다. 현재 활성 자료와 비활성 clean 탭을 검사할 때 같은 소유권 검사를 쓴다.

격리 Win32 소스 표적 `native_parked_dirty_reference_snapshot_requires_its_original_owner`는 합성 HWP/HWPX 두 탭을 수정하고 두 번째를 활성화한 채 실제 탭 소유권과 기존 읽기 전용 스냅샷 포트를 호출한다. 두 인용의 색인·파일 ID 구분, 교차 읽기와 다른 탭 소비 거절, 다른 프로필·업무 거절, 동일 바이트 파일 교체 후 이전 스냅샷 검증 거절을 단언한다. 저장 원본과 활성 탭을 보존하고 요청을 생성하지 않는다.

두 미저장 탭을 한 검색 결과로 발행하는 제품 허용은 유지 보류했다. 현재 생산 경로는 비활성 dirty 탭을 계속 거절한다. 다음 결합에는 검색 세대에 두 탭의 증명을 보유하고 게시와 단일 인용 승인 직전에 둘 모두를 다시 확인하는 작업이 필요하다. 현재 저장 자료 작업자와 출처 선택 계약을 재사용할 수 있으나, 탭 닫힘·두 번째 탭 리비전 변경의 실제 GUI 무전송과 결합된 발췌 승인은 이 후보에서 실행하지 않았다.

`git diff --cached --check` 통과. #05 검증과 경합하지 않도록 새 Rust 타입 검사와 링크, HWND 실행은 시작하지 않았다. 운영 모델·계정·외부 네트워크는 사용하지 않았다.

    cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests native_parked_dirty_reference_snapshot_requires_its_original_owner -- --ignored --test-threads=1 --nocapture
