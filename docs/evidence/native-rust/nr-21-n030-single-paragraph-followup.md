# NR-21 N030 · 승인된 본문 한 문단의 후속 읽기

기준 `206a0c927a7faa8fcc1eb57300fa86a22213372d`. 기존 1828은 선택 구역의 주소와 예산을 전송하고 응답을 읽기 전용 텍스트로 표시한다. 1830은 1828 전송이 정상 종료된 저장 문서에서만 사용할 수 있다. 1828 응답의 내용은 문단 선택에 사용하지 않는다.

1830에서 사용자가 승인 목록에 표시됐던 0부터 시작하는 문단 번호를 입력한다. 앞서 열거한 구역의 평문 문단 중, 4,000 Unicode 스칼라 안에 들어가는 한 문단만 검토할 수 있다. 주소는 첫 페이지 40개로 제한되며 4,001자 이상의 문단은 전체를 거절한다. 주소를 준비한 요청 하나마다 후속 확인을 한 번 시작할 수 있다. 확인을 취소했다면 1828부터 다시 진행한다.

전송 직전에 저장 원본의 파일 식별자와 해시, 활성 탭, 문서 리비전, 활성 구역, 업무·채팅·설정 리비전, 읽기를 제한하는 문서 보호, 검토 본문을 대조한다. 별도 동의창은 보낼 문단 전체와 기존 모델·루프백 주소를 표시한다. 로컬 작업자는 문서 본문 전송 정책을 적용하고 edit 도구와 채팅 기록 없이 응답을 텍스트로 표시한다.

```powershell
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --no-run --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
# 폐기용 프로필에서 위 명령이 출력한 테스트 실행 파일 사용
& $testExe --ignored --test-threads=1 --nocapture n030_seed_menu_sends_only_active_section_addresses_to_reviewed_loopback n030_read_seed_scope_review_produces_only_current_body_addresses
& $testExe --exact document_menu::tests::win32_menu_ids_match_only_genuine_menu_commands --test-threads=1
```

고정 엔진 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다.

가용 물리 메모리 3,342,696,448바이트에서 시작한 오프라인 단일 Windows 빌드는 3분 41초에 완료됐다. GNU 런타임 경로가 빠진 첫 시도는 의존성 링크에서 종료됐으며 기존 프로필과 GNU 런타임 경로를 복원해 제품 표적을 한 번 링크했다. 격리 HWND와 localhost 2건은 18.30초, 메뉴 ID 검사 1건은 0.01초에 통과했다.

실제 요청의 사용자 메시지에 표시된 문단 하나만 있었고 tools와 인증 헤더는 없었다. 4,001자 문단·표 앵커·첫 페이지 밖 문단, 승인창의 원본 변경·탭 변경·채팅 변경 및 취소에서 작업자가 생성되지 않았다. 기존 사전 승인 테스트는 HWP/HWPX의 구역·문서 리비전·탭·채팅 바인딩을 확인했다. 반환된 편집 모양 JSON은 텍스트로 표시됐으며 문서 리비전과 파일 바이트가 유지됐다. 설치 패키지, 별도 업무·포트·기관 정책 변경의 후속 전송 경합은 이번 실행에 포함하지 않았다.

로그는 작업트리의 `build/nr21-n030-followup`에 있다.

- `build-target.log` SHA-256 `113c1b8d42a18042f156af6ceb01a72bce3861c24b33c8c9ef19486acbca9c78`
- `run.log` SHA-256 `e6349bda51e83ba35ec1ad22dabe6c5d52f1c00bc1c74627cb69d87b4d9a7f6a`
- `menu.log` SHA-256 `b2edff77816eb69cd29141d888ff472b0bc21184b97fd7a002956892f07e719b`
