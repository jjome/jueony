# NR-21 N030 · 읽은 문단의 일회성 검토 증명

기준 `e273a50cbaa48fcf411efd03c16061c0f4c5876c`. 1830 전송 중에는 요청 번호와 주소·UTF-8 구간·편집기 정체성·문서 리비전·원본 경로/지문·탭·업무/채팅의 메타데이터만 대기 슬롯에 보관한다. 같은 요청이 정상 텍스트 응답으로 완료되고 현재 범위를 다시 확인한 경우에만 창 메모리에 일회성 증명을 만든다. 증명에 원문이나 응답을 보관하지 않는다.

1833은 증명을 꺼내 현재 선택이 읽었던 평문 문단의 UTF-8 구간 안에 있는지 확인하고 R10의 범위 검증을 재사용한다. 로컬 확인 창은 주소·선택 바이트 구간·선택 문구를 표시한다. 확인 뒤 해당 선택과 원본·업무·채팅을 다시 검증한다. 취소나 부적절한 선택도 시도권을 소진하며 탭 교체는 대기 및 완료 증명을 폐기한다.

이 제품 후보의 끝은 로컬 범위 확인이다. 1833은 모델 전송 작업이나 적용 가능한 편집 검토를 만들지 않는다. 후속 공급자·전송 내용 동의, 도구 응답 및 최종 편집 동의는 별도 연결 범위다.

```powershell
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --no-run --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
# 격리 프로필에서 위 명령이 출력한 테스트 실행 파일 사용
& $testExe --ignored --test-threads=1 --nocapture n030_successful_read_locks_only_one_local_selection_for_review n030_followup_revokes_authority_on_workspace_port_policy_or_seed_failure n030_seed_menu_sends_only_active_section_addresses_to_reviewed_loopback
& $testExe --exact document_menu::tests::win32_menu_ids_match_only_genuine_menu_commands
```

고정 엔진 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다.

가용 물리 메모리 4,742,410,240바이트에서 시작한 최종 Windows 오프라인 단일 작업 빌드는 1분 40초에 완료했다. 격리 HWND/localhost 3건과 메뉴 ID 1건이 통과했다. HWP/HWPX 각각에서 성공, 로컬 검토 취소, 다른 문단, 다른 탭, 업무 변경, 원본 변경, 1830의 HTTP 503을 시험했다. 1833은 전송 작업을 생성하지 않았고 기존 루프백 목적지의 추가 접속은 0건이었다. 이모지 구간 확인이나 취소 뒤 같은 증명으로 다시 검토할 수 없었다. 문서 리비전·원본 바이트가 유지됐다.

로그는 작업트리의 `build/nr21-n030-read-proof`에 있다.

- `build.log` SHA-256 `646ac4ac163a7ea45e8dec2b823b8f7289d5bdcb7827b2a5f2d1262ef3ddd854`
- `run.log` SHA-256 `0d3de9616ae04f129572f05a29bc0499a6316ea9ad06ef3a3dff3fee0a075942`
- `menu.log` SHA-256 `587e6602a2788c0bed9fe3072efc94bfb4591bce33729f9cebb5083950d14db4`
