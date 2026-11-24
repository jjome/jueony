# NR-21 A018 OpenAI 점 책갈피 배포 진입

기준은 `24369ef1aa57756f4ab68792768e7095e7071950`이다. 일반 Windows 앱의 AI 메뉴에 **OpenAI 점 책갈피 제안…**을 등록했다. 기존 선택 모델·자격증명·전송 검토·N045·비동기 응답 경로를 사용한다. 기존 재작성 도구, 다른 공급자, 키 저장 확인의 동작은 유지한다.

- 배포 후보의 허용 범위는 현재 OpenAI 설정의 `gpt-4.1-mini` 한 가지다. 다른 제공자나 모델, 범위 선택을 거절한다. 요청 전에 기존 엔진의 책갈피 보호 검사를 메모리 사본에서 실행한다. 이 단계에는 디스크 저장과 실제 편집이 없다.
- 요청에는 지정한 프롬프트와 단일 함수 `add_body_bookmark`만 제공한다. 문서 본문, 파일 경로, 구역·문단·캐럿 위치는 모델 인수에 포함하지 않는다. 응답은 완료된 함수 하나의 슬롯 0과 단일 이름으로 한정한다. 정상 응답 봉투의 메타데이터는 무시하며, 함수 인수의 여분 필드와 위치·다른 문서 지정은 거절한다.
- 배포 경로는 기존 고정 OpenAI HTTPS 목적지를 사용한다. 테스트 빌드에서만 기존 WinHTTP 루프백 포트를 주입하며, 포트가 없으면 요청 시작에 실패한다. 별도의 시험 메뉴와 자격증명 우회는 제거했다.
- 응답 이후 별도 편집 모달에서 이름과 대상 위치를 확인한다. 승인 뒤 현재 캐럿, 문서 소유자와 리비전, 원본 파일 변경 여부 및 같은 형식 사본을 검사한 다음 활성 문서에 한 번 적용한다.

## 재현

준비 엔진 `51a97fdb577378f1`의 패치 254개 이름과 SHA-256을 고정 worktree와 대조했다. Windows GNU Rust 1.93.1과 캐시를 사용했다. 테스트는 격리 Win32 데스크톱, 합성 키, `127.0.0.1`에서 실행했다. 사용자 계정·운영 키·외부 호스트는 사용하지 않았다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/a018-release-target'
Remove-Item Env:JUEONY_INSTITUTION_POLICY -ErrorAction SilentlyContinue
foreach ($filter in @('native_openai_bookmark_release_menu', 'native_institution_policy_guards_model_menu_dispatch', 'native_agent_point_bookmark_approval', 'native_openai_rewrite_wire_integration')) {
    cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --ignored --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu win32_menu_ids_match_only_genuine_menu_commands
```

실제 시험은 캐시 기반 `rustc` 빌드의 `build/rhwp-wrap/n045-app/a018-release-tests.exe`에서 실행했다. 실서비스 응답 호환성, 계정별 모델 가용성 및 실제 기관망은 미검증이다.

## 결과

격리 HWP·HWPX에서 각각 20개 사례가 통과했다. 타 제공자·모델, 보호된 표 포함 문서와 범위 선택은 worker 시작 전에 거절했다. 전송 미승인과 N045 정책 파일 오류에서 루프백 연결이 없었고, 응답 검토 전이나 편집 승인 후 캐럿이 바뀌면 적용하지 않았다. 정상 승인에서는 저장 전 원본 바이트 보존, 별도 엔진 재열기, 한 단계 Undo와 Undo 후 저장·재열기를 확인했다. 기존 N045, 내부 승인, 본문 재작성 및 메뉴 ID 검사도 통과했다.

시험 기능과 `--test` 없이 Windows GNU에서 최적화 링크한 `a018-release-editor.exe`를 생성했다. 실행 파일에서 새 배포 메뉴의 UTF-16 레이블을 확인했고 예전 시험 메뉴 레이블은 없었다. 배포 실행 파일에서 네트워크 요청은 실행하지 않았다.

| `build/rhwp-wrap/n045-app`의 로그 | SHA-256 |
| --- | --- |
| `a018-release-app.log` | `64e024467502543e8130d250bd72915a7dd51597535c01633eabce8d186c4938` |
| `a018-release-policy.log` | `02b8049974e86a04aac030482b72610903660a4e3d9c8a33ccd1cca6331d2cb4` |
| `a018-release-internal.log` | `6090a6f0dd736f8d607cc224c7ab40bdba8ff0e88db62af2b6c0cf25981441e0` |
| `a018-release-rewrite.log` | `ace696882b090f7c2ec5c8c2a56620af820753e28cb9223cee1e2f3d1b544afc` |
| `a018-release-ids.log` | `baece431d5b48d30dc862956c0c83852fe996e50be79b432ee6f2696dcc6dae7` |
| `a018-ordinary-build.log` | `25d57d2efe3ada1f6466466c4255caeb177ea577ce5c19c0d2e623c73d4b4e85` |
| `a018-release-registration.log` | `dddd81900966e1f9619237bfb5a4e5040614d8cebdcbd8feb5bba588c9ed58ee` |
