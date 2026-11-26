# NR-21 N030 · 본문 주소의 로컬 읽기 전용 요청

기준 `895a07216d19805c7459b7f50fc6dbc028ff4654`의 [사전 승인 후보](nr-21-n030-seeded-read-preflight.md)에서 이어간다.

Win32 AI 메뉴 `1828`에서 현재 구역의 범위를 먼저 승인하고, 로컬 모델과 포트를 고른 뒤 정확한 주소 JSON과 목적지를 별도로 검토한다. 승인 전후에 현재 창의 탭·구역·문서 버전과 업무·채팅·모델 설정을 다시 대조한다. 그 뒤 새 일회성 승인만 기존 키 없는 로컬 작업자에 넘긴다. 작업자 정책은 문서에서 생성한 주소를 문서 유래 자료로 분류한다.

정상 요청은 승인된 첫 본문 주소 페이지와 4,000 스칼라·40 문단 상한만 담는다. 읽기 전용 텍스트 응답으로 열리며 채팅 자동 저장이나 편집 후보 상태를 만들지 않는다. 이 단계의 공급자 범위는 사용자가 승인한 고정 `127.0.0.1` Chat Completions 경로다. 후속 문단 읽기 또는 편집 도구를 제공하지 않는다.

```powershell
cargo test --no-run --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
# 폐기용 프로필에서 위 명령이 출력한 테스트 실행 파일 사용
& $testExe --ignored --test-threads=1 --nocapture n030_seed_menu_sends_only_active_section_addresses_to_reviewed_loopback n030_read_seed_scope_review_produces_only_current_body_addresses
```

고정 엔진 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. Windows 링크 시작 전 가용 물리 메모리는 4,184,690,688바이트였고 오프라인 단일 작업으로 링크했다. 실제 격리 HWND 시험은 2건 통과, 0건 실패(8.56초)였다.

- 메뉴 시험은 두 번째 구역의 본문 주소 40개와 예산만 localhost 요청 한 건에 포함함을 확인했다. 범위 취소·목적지 취소·채팅·모델 설정·탭 변경은 각각 연결 0건이었다. 응답의 모의 편집 JSON은 텍스트로 표시됐고 문서 버전과 원본 바이트는 유지됐다.
- 사전 승인 시험은 합성 HWP/HWPX 양형식의 구역 경계, 취소, 문서 버전 재개방과 4,000 스칼라 제한을 별도로 확인했다. 패키징된 설치본과 주소 기반 후속 읽기 도구는 이번 시험 범위 밖이다.
- 작업트리 로그 `build/nr21-n030-read-seed-menu/menu-build.log` SHA-256 `fc834cf2ea04aa0d4686e04b4f5d7c11268d9ff15bd88410ae7b2d014e02c0fd`.
- 작업트리 로그 `build/nr21-n030-read-seed-menu/menu-run.log` SHA-256 `b5cd661626d2dc4e86f07ad2774d9071ab763aefcc3ea464b8b0965eb28edaa9`.
