# NR-21 N032 · 게시된 초안의 후속 저장 실패

기준 `da457c1948669180b202502d165622fd1bde8149`. 기존 BodyDraft 메뉴에서 합성 OpenAI 응답을 받고 사용자가 로컬 적용을 승인하면 제목 없는 탭으로 문서를 게시한다. 작업 완료는 한 번만 소비된다. 별도 사본 저장은 대상 충돌을 `FileError::TargetExists`로 반환하며 성공한 저장 영수증이 있을 때만 현재 열린 문서에 파일 경로를 연결한다.

이번 변경은 기존 Win32 메뉴 하니스에 검증을 추가한다. 새 탭과 정확한 초안이 보인 뒤, 합성 파일이 이미 차지한 대상에 제품의 `Preview::save_new_file`을 호출한다. 대상 충돌 뒤 같은 완료 타이머 메시지를 두 번 보내고 초안 탭·탭 수·본문·리비전·미저장 상태, 원본과 기존 대상의 바이트를 대조한다. 새 루프백 리스너와 요청/검토 상태로 자동 재호출의 유무를 확인한다. 이후 하니스의 기존 명시적 저장과 Undo 검사를 실행한다. 이 차수는 Shell 저장 선택창의 동작보다 탭 확정 이후 제품 저장 서비스의 실패 경계를 검사한다.

기존 N032 선택 읽기 재계획은 첫 HTTP 503 뒤 별도 사용자 재승인에 한해 한 번 허용된다. 이미 게시한 초안의 후속 파일 저장은 그 재계획 경로로 이어지지 않는다. 제품 코드, 일반 편집 정책, 자동화 범위는 변경하지 않았다.

```powershell
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --no-run --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
# 격리 프로필에서 위 명령이 출력한 실행 파일 사용
& $testExe --ignored --test-threads=1 --nocapture a001_openai_menu_sends_only_approved_prompt_and_opens_an_approved_new_tab n032_regular_menu_reads_and_replans_without_document_edits
```

고정 엔진 준비 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`. 가용 메모리 4,326,842,368바이트에서 시작한 오프라인 단일 Windows 빌드는 2분 30초에 완료했다. 격리 표적 2건은 8.62초에 통과했다.

HWP·HWPX 원본에서 각각 게시 후 저장 충돌을 확인했다. 기존 대상과 원본 바이트는 그대로였고, 미저장 초안의 탭·본문·리비전은 유지됐다. 완료 신호 두 번 재전달에서 추가 연결·검토·탭·편집이 없었다. 하니스의 후속 명시 저장은 성공했고 Undo 한 번으로 초안의 본문 삽입이 되돌아갔다.

별도 N032 회귀는 양형식 각각 503 뒤 명시 재승인, 두 번째 503, 재계획 거절, 재계획 정책 차단, 요청 취소, 선택 변경을 확인했다. Shell 저장 선택창·설치 키트·실제 공급자는 실행하지 않았다.

- `build/nr21-n032-partial-outcome/build.log` SHA-256 `09a077aa020e965cb1d10b09d236b6f52fbe16a4ba7b0afa26ff2d06796f875c`
- `build/nr21-n032-partial-outcome/run.log` SHA-256 `70e945b1bb9cd37311220d7bdc414c33da81d7895ad85266c7b9f3de37ad9de8`
