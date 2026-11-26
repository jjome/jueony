# NR-21 N030 · 읽은 구간의 별도 교체 제안

기준 `f3a3f929bbf282e6ab27ef93c7b9eeecb7b58fc7`. 1836은 메모리의 일회성 읽기 증명을 소비하며, 지정한 구간이 같은 평문 문단 안에 있고 기존 R10 단일 문자 서식 제한을 통과해야 한다. 1830은 텍스트 응답을 표시하고 1833은 계속 로컬 확인만 수행한다.

1836은 기존 OpenAI Responses의 `gpt-4.1-mini`와 외부 전송 확인을 사용한다. 확인 화면의 고정 입력은 편집 지시와 선택한 한 구간만 포함한다. 임시 키는 저장하지 않는다. 기관 정책이 허용하고 최초 동의 전의 정책 지문이 유지돼야 전송한다. 공급자 응답은 슬롯 0의 단일 도구 호출, 최대 1,024 Unicode 스칼라의 비어 있지 않은 한 줄만 허용한다.

R10 검토 응답과 지연 적용 시 원본 경로/지문과 활성 업무·채팅 리비전을 다시 대조한다. 편집 적용은 기존 별도 비교 확인, TSF 가드, 파일 바인딩 및 원자적 교체를 사용한다. 취소하거나 검토가 만료되면 초기 읽기부터 다시 진행한다.

```powershell
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --no-run --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
# 격리 프로필에서 위 명령이 출력한 테스트 실행 파일 사용
& $testExe --ignored --test-threads=1 --nocapture n030_read_range_edit_requires_separate_transmission_and_application n030_successful_read_locks_only_one_local_selection_for_review
& $testExe --exact document_menu::tests::win32_menu_ids_match_only_genuine_menu_commands
& $testExe --test-threads=1 --nocapture g019_agent_approval_does_not_apply_during_tsf_composition
```

#16 영수증 SHA-256은 `e87cd7d9d6f5eecc1d8fbf0373a0c9b9e3a581a6dbf3e3a8e2c60e888a875e51`이고 고정 엔진 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 첫 컴파일에서 시험의 임시 참조 수명 오류를 보정했다. 최종 빌드는 가용 물리 메모리 3,338,084,352바이트에서 시작해 오프라인 단일 작업으로 2분 27초에 완료됐다.

격리 HWND/localhost 2건, 메뉴 ID 1건, 공통 G019 TSF 조합 차단 1건이 통과했다. 1836 시험은 HWP/HWPX 각각 11개 경우를 검증했다. 전송 취소·동의 직전 업무/정책 변경에서 연결 0건, 슬롯 1·1,025자 응답에서 적용 검토 없음, 적용 취소·확인 후 채팅/탭/정책/원본 변경에서 문서 리비전과 이력 유지였다. 정상 응답의 이모지 한 구간만 교체되고, 따로 저장한 사본 재열기에서 서식 유지, 한 번의 Undo 복원, 두 번째 Undo 항목 없음과 원본 파일 바이트 보존을 확인했다. G019는 같은 적용 컨트롤러의 실제 조합 중 승인 소모를 양형식에서 확인한다. 1836 전용 IME 조합 시나리오, 설치 키트, 실제 공급자 계정은 실행 범위에 포함하지 않았다.

작업트리 로그는 `build/nr21-n030-read-edit`에 있다.

- `build.log` SHA-256 `91f1f7d7757651d18bb74416a4ba53e18eea7f91d381aa28c473923b5e399884`
- `run.log` SHA-256 `5dadd7ad8ef28b76489d9b9cb4e4352141e133fa7efeaa9279cea15c6566c7b7`
- `menu.log` SHA-256 `b877feea22cafd4de340b5c2e9746e116b755c8a16926aa0e96a405514eaf002`
- `tsf.log` SHA-256 `a89447f7c6d3f46a642d81ebf6332adab7a36357be02ceb6cda7b394f716f6ea`
