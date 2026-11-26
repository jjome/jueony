# NR-21 N031 · 승인된 선택 읽기 결과 한 번 표시

기준 `7e0e7a212b3fb94565a03aa705a8b5b34794bb8f`. 기존 1700은 선택 원문을 먼저 보여 주고 승인 뒤 로컬 결과 창을 열었다. 이번 변경은 승인 토큰을 소비할 때 기존 `ApprovedDocumentContext::read`를 한 번 실행하도록 연결하고, 승인 전후의 탭·업무/채팅 세대·원본 지문 및 입력 잠금을 대조한다. 엔진의 문단 주소와 Unicode 스칼라 범위는 기존 정확한 UTF-8 선택에서 계산한다. 승인·결과 창이 열려 있는 동안 같은 메뉴의 재진입을 차단한다.

기존 N032의 1654는 별도 동의가 있는 모델 텍스트 제안이며 503에서만 한 번 재계획한다. N030의 1836은 별도 전송 및 적용 승인을 가진 편집 경로다. 이번 1700 연결은 로컬 읽기 결과이며 두 경로의 공급자 및 편집 동작을 변경하지 않는다. 1654가 사용하는 공용 선택 승인 토큰의 로컬 읽기는 동일한 컨텍스트 포트를 이용한다.

```powershell
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --no-run --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
# 격리 프로필에서 위 명령이 출력한 실행 파일 사용
& $testExe --ignored --test-threads=1 --nocapture n031_one_approved_read_displays_the_current_selection_once n032_regular_menu_reads_and_replans_without_document_edits n030_read_range_edit_requires_separate_transmission_and_application
```

고정 엔진 준비 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`. 가용 물리 메모리 3,728,044,032바이트에서 시작한 오프라인 단일 작업 빌드는 3분 02초에 완료됐다. 격리 Windows 표적 3건이 25.01초에 통과했다.

- N031은 HWP·HWPX마다 승인 창에 재진입을 시도하고, 정상 승인에서 같은 리비전의 이모지 한 개만 결과 창에 한 번 표시했음을 확인했다. 결과 창에서 중복 실행도 시도했다. 승인 거절과 승인 중 업무·원본·탭/문서 변경은 결과 0건, 입력 잠금은 승인과 결과 모두 0건이었다. 테스트용 모델 포트 호출·루프백 연결·읽기에 따른 문서 수정 및 Undo 항목은 모두 0건이었다.
- 기존 N032에서는 양형식 각각 503 후 성공의 요청 2회·결과 1회, 두 번째 503의 요청 2회·결과 0회, 거절·정책 차단·취소·선택 변경의 최초 요청 1회·결과 0회를 재확인했다. 읽기 요청에는 편집 도구 선언이 없었다.
- 기존 N030 1836은 양형식의 별도 전송·편집 동의와 저장/Undo 회귀를 통과했다. 1700 전용 실제 IME 조합, 설치 키트, 실제 공급자는 실행하지 않았다.

- `build/nr21-n031-result/build.log` SHA-256 `32e48d2d6d35d17e23a81479918fb23ac94e577d589f2d516ffdb0d4e2fd8c88`
- `build/nr21-n031-result/run.log` SHA-256 `34dbc8824db63d244dbe1f5430c910af345fdcbf393e65ce13a4aede7acb4aa9`
