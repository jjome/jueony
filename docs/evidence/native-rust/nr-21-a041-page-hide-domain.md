# A041 HWPX 쪽 감추기 도메인 편집

기준 9efc550d98d41ecabf23e64c9c6795ff9807674a. 기존 HWPX 래퍼가 소유권을 증명하는 단순 본문 한 구역의 내부 쪽만 지원한다. Jueony 미리보기는 편집기, 문서 리비전, 쪽, 기존 여섯 플래그와 파일 바인딩을 캡처한다. 적용은 캡처를 소비하고 현재 상태를 확인한 뒤 기존 선택적 히스토리 경로를 거친다. 무변경은 새 히스토리를 추가하지 않는다.

합성 HWPX에서 여섯 플래그, 다른 쪽·앱·오래된 리비전·외부 파일 변경 거절, 현재 쪽 외 레이아웃과 구역 속성 유지, 단일 Undo/Redo, 사본 저장·재열기 및 원본 바이트 보존을 확인했다. 한 구역만 지원하므로 다른 구역이 있는 문서의 편집은 지원 범위 밖이다.

Windows GNU Rust, 준비 엔진 51a97fdb577378f1, 오프라인 캐시와 폐기 프로필을 사용했다.

    cargo test --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/native-six/cargo-target --test native_page_hide -- --nocapture --test-threads=1

1건 통과, 실패 0건. build/rhwp-wrap/a041-domain/test.log SHA-256 1da12ad37faca3e096d4538bb1d8ffcfbe7ccaef99ae0d43137f0f7248c06b68.

출시 메뉴, Win32 모달, Agent, HWP 및 복합 문서는 후속 범위다. 전체 Cargo는 실행하지 않았다.
