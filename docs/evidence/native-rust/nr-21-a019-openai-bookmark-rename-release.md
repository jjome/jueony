# NR-21 A019 OpenAI 점 책갈피 이름 변경 출시 경로

기준은 `0a5d7f17e5b00144a59416a6da8330eccc7bb7d8`이다. 기존 A018 흐름의 OpenAI 모델·키 설정, 전송 검토, N045와 비동기 작업을 재사용해 AI 메뉴에 **OpenAI 점 책갈피 이름 변경 제안…**을 등록한다. 현재 지원 설정은 `gpt-4.1-mini`다. 다른 공급자나 모델, 선택 범위, 현재 캐럿에 점 책갈피가 없는 경우에는 요청을 시작하지 않는다. 이름 변경이 지원되는 구조인지 같은 형식의 메모리 사본에서 먼저 검사한다.

응답 스키마는 `rename_body_bookmark` 한 건의 슬롯 0과 새 이름 `name`으로 제한한다. 기존 이름·주소·리비전·캐럿은 로컬 승인 대상에만 보관한다. 기존 탭과 캡처가 맞고, 별도 편집 모달에서 명시 승인한 뒤 동일 형식 사본의 저장·재열기 검사에 통과해야 적용한다. 현재 책갈피 이름을 지정하는 필드나 주소와 복수 호출은 거절한다. 배포는 기존 고정 OpenAI 목적지를 사용하고 격리 테스트는 기존 주입 포트만 사용한다.

## 재현

Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1`의 매니페스트와 기준 패치 254개 이름 및 SHA-256을 확인했다. 실제 시험은 캐시 기반의 `build/rhwp-wrap/n045-app/a019-release-tests.exe`에서 실행했다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/a019-release-target'
Remove-Item Env:JUEONY_INSTITUTION_POLICY -ErrorAction SilentlyContinue
foreach ($filter in @('native_openai_bookmark_rename_release_menu', 'native_openai_bookmark_release_menu', 'native_institution_policy_guards_model_menu_dispatch', 'native_openai_rewrite_wire_integration')) {
    cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --ignored --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu win32_menu_ids_match_only_genuine_menu_commands
```

실제 사용자 프로필·운영 키·계정·외부 호스트는 사용하지 않았다. 실계정 간 정책과 권한 차이, 실서비스 응답 및 실제 기관망은 미검증이다.

## 결과

HWP·HWPX 각각 16개 사례가 통과했다. 책갈피 없는 캐럿, 범위 선택, 타 공급자와 설정 모델은 작업 시작 전에 거절됐다. 전송 미승인과 N045 정책 오류에서는 로컬 연결이 없었고, 정상 요청은 합성 허용 정책을 통과했다. 비교 모달 취소·동명·승인 후 캐럿 이동에선 이름이 그대로였다. 정상 적용은 저장 전 디스크 원본을 보존했고, 저장·재열기에서 이름과 기존 주소를 확인했다. Undo 한 번으로 기존 이름을 복원했다.

시험 플래그 없는 최적화 `a019-release-editor.exe`에서 A018과 A019 양쪽 메뉴 레이블을 확인했다. 로컬 포트 오류 문자열은 일반 실행 파일에 나타나지 않았다. 일반 실행 파일로 외부 호출은 실행하지 않았다. 기존 A018 출시 메뉴, N045, 본문 재작성, 메뉴 ID의 실행 검사도 통과했다. A019 명령 ID는 최근 문서용 1600–1609 범위를 피해 1610을 사용한다.

| `build/rhwp-wrap/n045-app` 로그 | SHA-256 |
| --- | --- |
| `a019-release-app.log` | `3edd40a49f5a09eca67156cfdcc64436083ebb18aa56fd0986175b4d613d4bc1` |
| `a019-release-policy.log` | `9ca39453d00ea89b81141df1c9bee422d90ac0ed96851c2bcf8216bef2ae2d99` |
| `a019-release-internal.log` (A018 출시 메뉴) | `2b30b066fa845692b96df4b22049c92ecd469316c61b2c4707395690a4240a28` |
| `a019-release-rewrite.log` | `da3404741661d7be7689b9e14491216defd54b5e7dfb1324aff71ff61670d942` |
| `a019-release-ids.log` | `16983f3b84fe3a60dfb3646b7be1922469e4e561490299af2b131b3ea5f1a6f4` |
| `a019-ordinary-build.log` | `e43633b3bb076d616b79e388b85ffcc3b8b8b03a07cb530f8e3c51a503a7e2aa` |
| `a019-release-registration.log` | `d5dbf3a253a271b611308f55a9fd16f3a3a1db8a984025f0b92cf5674fc3e9db` |
