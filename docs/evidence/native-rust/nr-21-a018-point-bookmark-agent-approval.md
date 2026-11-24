# NR-21 A018 점 책갈피 내부 승인

기준은 `05d11836a4fbdad98ac221ab650f3a27b2c74308`이다. [앞선 계약 조사](nr-21-a018-point-bookmark-agent-contract.md)의 별도 책갈피 타입을 구현했다.

- 내부 호출은 `Preview::capture_agent_bookmark`로 일반 본문 캐럿을 캡처한 뒤 `WindowState::review_agent_bookmark(hwnd, target, calls)`로 전달한다. `AddBookmarkCall`은 슬롯과 이름 문자열만 받는다. 슬롯은 0이고 제안은 한 개여야 한다. 모델 공급자 요청·응답 스키마와 재작성 메뉴에는 이 호출을 등록하지 않았다.
- 캡처한 편집기·문서 버전·문단·UTF-8 캐럿·문단 지문을 승인 전과 적용 직전에 대조한다. 범위 선택과 셀은 캡처에서 거절한다. 같은 이름은 검토 전에 거절하고, 본문 구조 및 위치의 편집 가능 여부는 기존 책갈피 엔진에서 검사한다.
- 기존 Win32 비교 모달에 구역·문단·UTF-8 위치와 이름을 표시한다. 대기 ID는 명시 승인 후에만 소비할 수 있다. 취소·위조 메시지에는 권한이 생기지 않는다.
- 적용 시 기존 원본 변경 검사를 유지한다. 같은 형식의 새 임시 사본에서 편집하고 저장·재열기한 뒤 페이지와 책갈피 목록을 비교한다. 새 점 책갈피의 주소·이름·위치를 검사한 후 활성 엔진에서 한 번 적용한다. 사용자가 저장 메뉴를 누르기 전까지 원본 바이트를 유지한다.

## 재현

준비 엔진 `51a97fdb577378f1`의 매니페스트 254개 패치 이름과 SHA-256을 기준 worktree와 대조했다. 기존 Windows GNU 의존성과 Rust 1.93.1로 앱 테스트 바이너리를 빌드했다. 실제 실행은 `build/rhwp-wrap/n045-app/a018-tests.exe`에 아래 테스트 필터를 전달했다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/a018-target'
foreach ($filter in @('native_agent_point_bookmark_approval', 'native_agent_review_queue_integration', 'native_openai_rewrite_wire_integration')) {
    cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --ignored --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' 'agent_review::tests::' -- --nocapture
```

합성 HWP·HWPX와 비활성 Win32 데스크톱만 사용했다. 실제 공급자 wire 연동, 계정·키·사용자 프로필·기관망, 복합 문서의 책갈피 추가, 전체 릴리스는 이 검증 범위 밖이다.

## 결과

HWP·HWPX에서 각 11개 사례를 통과했다. 범위 선택, 잘못된 슬롯, 두 이름을 제안하는 복수 호출, 기존 동명, 미승인 적용 메시지, 모달 취소, 다른 캐럿·리비전·탭, 표 포함 문서의 보호, 정상 적용을 검사했다. UTF-8 문자 중간 바이트와 존재하지 않는 문단 주소를 직접 캡처하는 경우도 거절됐다. 정상 적용 후 실제 저장 메뉴로 저장하고 별도 엔진으로 열어 본문과 점 책갈피를 재확인했다. Undo 한 번 후 다시 저장·재열기했을 때 본문은 같았고 책갈피는 사라졌으며 추가 Undo 항목도 없었다.

로그는 `build/rhwp-wrap/n045-app`에 있다.

| 로그 | 결과 | SHA-256 |
| --- | --- | --- |
| `a018-app.log` | 두 형식에서 네이티브 승인 사례 통과 | `dd0c13315cc68cd315a384026ec84be09ba05bfd8a52a8f5725958ee34a6e059` |
| `a018-atomic.log` | 기존 승인·사본 검사 22개 통과 | `492943a82988a2bb44648bf11191a54adc5f0990cf77dfeca53f4f13b551076a` |
| `a018-r12.log` | 기존 Win32 검토 큐 통과 | `309e78de4c81b4adc5db4ee1125e0991261c91a9849210951e3dfd883231e331` |
| `a018-wire.log` | 기존 OpenAI 합성 WinHTTP 통과 | `b1707c3abae0da21e8835382c0ab6a57a02d4c834bc52da02fc197eff5ad438f` |
