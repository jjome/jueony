# NR-21 N031 · 선택 본문과 현재 쪽 배치의 결합 읽기

기준 `695cef894fd28c43511ce5cc7b92dbaf4a2e99fc`. 1844는 기존 G125에서 현재 표시 쪽의 표 넘침 증거 한 건을 가져온다. 일반 본문 한 문단의 선택 양끝이 그 쪽에 있을 때만 기존 선택 읽기 승인을 열고, 승인 뒤 읽기 컨텍스트를 한 번 호출한다. 외부 전송 확인은 실제 OpenAI Responses 목적지, 선택 본문 및 숫자 배치 증거를 함께 표시한다. 기관 정책의 `selected_body` 분류를 적용한다.

본문과 배치는 하나의 고정 payload로 전달되며 도구를 선언하지 않는다. 대상은 편집기·문서 리비전·탭·쪽·원본 파일·업무/채팅 세대와 정확한 선택에 바인딩된다. 응답은 기존 배치 전용 경로의 단일 메시지·1,024자 한 줄 제한과 별도 표시 확인을 따른다. 1660 배치 전용은 선택 본문을 담지 않는다.

```powershell
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --no-run --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
# 격리 프로필에서 위 명령이 출력한 실행 파일 사용
& $testExe --ignored --test-threads=1 --nocapture n031_combined_body_and_layout_requires_exact_dual_approval g125_regular_menu_sends_only_current_table_geometry
& $testExe --exact document_menu::tests::win32_menu_ids_match_only_genuine_menu_commands
```

준비 엔진 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 가용 메모리 4,405,760,000바이트에서 시작한 오프라인 단일 작업 링크는 3분 56초에 완료됐다. 격리 HWND/localhost 2건과 메뉴 ID 검사 1건이 통과했다.

HWP/HWPX 각 9개 경우에서 배치 조회는 한 번, 승인한 본문 읽기는 최대 한 번이었다. 두 동의를 받은 정상 경로는 선택한 이모지와 현재 쪽 배치 경고 한 건을 한 요청으로 전송하고 결과를 한 번 표시했다. 인접 문구와 도구 선언은 payload에 없었다. 로컬 읽기 취소·전송 취소·본문 권한 없는 정책에서 연결은 0건이었다. 응답 전 선택·쪽 변경 및 취소, 위조 도구·중복 응답은 결과 표시가 0건이었다. 완료 메시지를 두 번 전달해도 재조회·재전송·편집·Undo는 발생하지 않았고 원본 바이트가 유지됐다. 1660 회귀는 배치 숫자만 전송하는 기존 경계를 재확인했다. 설치 키트 및 실제 제공자는 미실행이다.

- `build/nr21-n031-combined/build.log` SHA-256 `d3dbd0a096a1ae0659860fd849e79787e979a03d9a106b35510fddb621b8731d`
- `build/nr21-n031-combined/run.log` SHA-256 `1344721f9bdae9d2c54e45f90696eb1978082e01afbf6c8949e0135049de4bcc`
- `build/nr21-n031-combined/menu.log` SHA-256 `f153f5816439ba9e4a9dcba84b4d11365276353231a1bcfab0f97b88cebbcc62`

## 결과 표시 승인 도중 업무 왕복

기준 `420ad97d0056b93cc9431508890560b0f4ee3ded`, 공식 257패치. N032의 늦은 제안 가드와 달리 결합 N031은 이미 `review_model_layout_audit`에서 결과 표시 확인 전후에 업무·채팅·리비전, 탭과 문서 원본, 표시 쪽 및 선택을 검사한다. 제품 코드를 수정할 필요는 없었다.

HWP·HWPX 각각 합성 localhost 응답의 표시 확인 창이 열린 동안 다른 저장 핸들로 원래 업무에서 다른 업무로 갔다 돌아오는 회귀를 추가했다. 정상 승인과 취소도 같은 시험에 포함한다. 추가 사례는 표시 확인 1회와 실제 결과 표시 0회, 배치 스캔 1회와 본문 관찰 1회, 편집·Undo 0회, 원본 바이트 보존을 검사한다.

SHA-256 `f3f7be4320b15defa66784b62c2f1fd7627f4c82e18d85ef1e8ef5c48ab49a98`을 대조한 기존 23차 격리 EXE에서 아래 N031의 기존 사례와 `g125_regular_menu_sends_only_current_table_geometry`가 각각 통과했다. G125는 양형식에서 응답 도착 전 업무가 바뀐 경우도 확인했다. 신규 확인창 안 업무 왕복은 다음 격리 링크에서 실행해야 한다. 기존 실행 로그는 `build/rhwp-wrap/n031-owner-420ad97d/baseline.log`다.

```powershell
& $isolatedExe --exact window::window_model_agent_test::window_g125_model_test::n031_combined_body_and_layout_requires_exact_dual_approval --include-ignored --nocapture --test-threads=1
```
