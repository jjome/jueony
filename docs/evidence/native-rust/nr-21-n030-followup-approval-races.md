# NR-21 N030 · 후속 문단 전송의 승인 경합

기준 `75e09c30de0179bbd07b2f7323c8e1c1442d5d61`. 격리 Win32 HWND에서 기존 메뉴 1828과 1830을 사용한다. 합성 HWPX에는 승인 대상 문단과 같은 주소 목록의 두 번째 문단을 넣는다. 시험은 원래 포트와 대체 포트의 루프백 리스너를 둘 다 열어 두고 추가 연결을 검사한다.

격리 저장소에서 1830 승인 직전에 업무를 바꾸거나 소유 채팅의 모델 설정을 변경한다. 첫 시도에서 로컬 루프백 포트를 채팅 설정으로 저장하려 했으나 기존 저장소가 `CorruptSnapshot`으로 거절했다. 최종 시험은 저장소가 지원하는 합성 모델 설정 변경을 사용한다. 기관 정책 시나리오에서는 시험 프로세스에만 합성 거절 정책을 지정한다. 1828 종료 시나리오는 localhost HTTP 503 응답과 진행 중인 1828의 Win32 취소 확인을 사용한다. 각 시나리오에서 1830을 다시 눌러 두 번째 주소의 본문을 새 승인 없이 선택할 수 없는지 검사한다.

```powershell
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --no-run --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
# 격리 프로필과 정책 환경 변수가 비어 있는 시험 프로세스에서 실행
& $testExe --ignored --test-threads=1 --nocapture n030_followup_revokes_authority_on_workspace_port_policy_or_seed_failure n030_seed_menu_sends_only_active_section_addresses_to_reviewed_loopback
```

고정 엔진 준비 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`.

가용 물리 메모리 4,077,588,480바이트에서 시작한 최종 오프라인 단일 빌드는 35.17초에 완료됐다. 격리 HWND 테스트 2건이 14.79초에 통과했다. 업무·소유 채팅 설정·기관 정책 변경, 1828의 HTTP 503·진행 중 취소까지 다섯 경우 모두 양쪽 포트에 추가 연결 0건이었다. 1830을 다시 호출해도 두 번째 주소 선택 창과 전송 작업자가 시작되지 않았다. 기존 정상 전송도 통과했고 문서 리비전과 원본이 유지됐다. 제품 코드는 수정하지 않았다.

작업트리 로그는 `build/nr21-n030-approval-races`에 있다.

- `build.log` SHA-256 `7b57e60e299fe1a555f6b9f5745ab8b4a309f3863520f91fd4cf7cd70954a32b`
- `run.log` SHA-256 `45d7a71ac86a9a42d9321be10e5a9a0f2853185a6dad590df75021786c6ad05b`
- `run-rejected-fixture.log` SHA-256 `3bea6753a0af3f5c67c8b07233e85fcaaf9a782e463eec275b490b21b5c0aaa5`
