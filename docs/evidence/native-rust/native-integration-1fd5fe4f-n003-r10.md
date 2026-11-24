# NR-21 N003 합성 전송과 R10 검토 경계 통합

기준 `1fd5fe4f33734d15f6e2a3e500836f4675b60456`에 N003 합성 wire `f279fdc2`와 R10 경계 검증 `4b578ba8`을 충돌 없이 적용했다. 검증 소스는 `61e6d138d20fb15a7c8ec96a289ae6d056eb9381`이다. N003 신규 wire 메서드는 `native-isolated-desktop-tests`와 `model-loopback-tests`가 모두 켜져야 포함된다. 이번 변경에는 메뉴나 `WM_COMMAND` 배선 변경이 없다. 기존 수동 병합 셀 분할과 A018·A019·A020 출시 메뉴를 유지한다.

## 재현 환경

Windows GNU Rust 1.93.1, LLVM-MinGW, 준비 엔진 `51a97fdb577378f1`과 기존 worktree 캐시를 사용한다. 로컬 로그와 스크립트는 `build/rhwp-wrap/integrate-n003-r10`에 있다. 동일 폐기 작업 프로필에 `LOCALAPPDATA`, `APPDATA`, `USERPROFILE`, `TEMP`, `TMP`를 두고 표적은 순차 실행한다. N003은 비활성 데스크톱, 임시 양형식 문서, 합성 기관 정책과 합성 키로 WinHTTP `127.0.0.1`만 연결한다. R10은 합성 HWPX와 메모리 provider 및 전송 콜백을 사용한다.

```powershell
$common = '--release','--locked','--offline','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/native-six/cargo-target'
cargo build @common --bins
cargo test @common --test native_r10_context_boundary -- --exact r10_context_permission_and_review_lifetime --nocapture --test-threads=1
cargo test @common --all-targets --no-fail-fast -- --test-threads=1
$filters = 'native_openai_split_primary_loopback_approval', 'native_agent_split_primary_approval_preserves_both_formats', 'split_primary_copy_failure', 'native_openai_bookmark_release_menu', 'native_openai_bookmark_rename_release_menu', 'native_openai_bookmark_delete_release_menu', 'native_institution_policy_guards_model_menu_dispatch', 'win32_menu_ids_match_only_genuine_menu_commands'
foreach ($filter in $filters) {
    cargo test @common --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests $filter -- --include-ignored --nocapture --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "$filter failed ($LASTEXITCODE)" }
}
```

표적 Win32 실행에는 동일한 두 기능을 지정해 로컬 캐시에서 직접 Rust 테스트 바이너리를 만들었다. 운영 모델·실계정·운영 키·외부망, R10의 실제 provider HTTP 인용, 복합·중첩 셀, 물리 사용자 입력은 범위 밖이다.

## 검증 결과

격리 Windows 표적 8개가 통과했다. 첫 샌드박스 실행은 테스트 시작 전 `CreateDesktopW` 접근 거부 `0x80070005`로 종료됐다. 동일 바이너리를 같은 폐기 설정과 권한을 얻은 실행에서 성공적으로 재검증했다.

- N003은 HWP·HWPX 각각 11개 사례를 검증했다. 전송 취소·N045 정책 읽기 오류·지원 밖 모델은 연결하지 않았다. 정상 요청의 도구 스키마는 정수 슬롯 0만 허용했다. 잘못된 슬롯 값과 타입, 중복 호출, 주소·좌표 주입은 거절됐다. 응답 대기 중 문서가 바뀌면 사용자 편집을 보존하고 편집 검토를 열지 않았다. 전송 승인 뒤 별도 편집 검토를 취소하면 적용되지 않았다.
- 명시 편집 승인 후 같은 형식에 저장해 재열고 주 셀의 두 문단과 이웃 셀을 확인했다. Undo 한 번으로 원래 병합이 복원됐고 두 번째 Undo에는 추가 편집이 없었다. 원본 파일 바이트를 유지했다. 기존 내부 승인 및 사본 실패 보호 역시 통과했다.
- A018·A019·A020 메뉴의 승인 경로와 N045 기관 정책을 확인했다. 실제 Win32 메뉴 등록 시험이 세 릴리스 ID `1599`, `1610`, `1611`을 확인했다.
- 일반 오프라인 릴리스는 종료 코드 0이다. 기본 기능 릴리스 PE에 A018·A019·A020 wire 도구 문자열 3개가 모두 있고, N003 도구 문자열 `split_primary_merged_cell`과 격리 테스트 진입점은 없다. 기준과 메뉴 선언·라우팅에 차이가 없음을 대조했다. PE SHA-256은 `0d8d035ba548e8e02bebfbb248eceec119266817284f74b37116e7fd5ad49750`이다.
- R10 기본 기능 Windows 표적은 1건 통과, 실패 0건, 필터 제외 30건이다. 동의 없음·다른 모델 동의에서는 전송 호출이 0회였다. 참고 검토 취소·자료 변경·업무 변경을 거절했고, 승인한 발췌만 전달했다. 시작·전송·해석·적용 오류 및 검토 취소 뒤 대기 상태를 비웠고 원본·본문·Undo를 보존했다.
- 같은 소스의 전체 Windows 오프라인 Cargo는 종료 코드 0이다. 59개 타깃에서 477건 통과, 실패 0건, 기본 제외 29건이다. 별도 Win32 기능 빌드 및 R10 표적 실행은 이 집계와 중복될 수 있다. PDF 관련 시험에서는 `JUEONY_PDFTOTEXT`로 기존에 검증된 로컬 Poppler의 `pdftotext.exe`를 지정했다.

| 로그 또는 바이너리 | SHA-256 |
| --- | --- |
| `editor.exe` | `b549d0de96756019e1be742689a4aa5561f51279b7ab18cc26633d5e016c01d2` |
| `native_openai_split_primary_loopback_approval.log` | `910a1df2d64900b804cee225759eefbbb3beb2862bb4aa19342034f6f95fb9c3` |
| `release.log` | `16f5ed73118f585a487c93436de53cf45898f1562bb76195e9fc74c897c6621e` |
| `menu-audit.log` | `56850414e55ed75c86b4df782dd4cf1cc44a47fdb44a2f13376199574e830cc1` |
| `r10.log` | `c19a5b44603a7f9f29e3d9ad92936a0eff5aca3f8e053681ad016ad193c72439` |
| `cargo.log` | `9bd4e72ddd6f797896af20d6685479ab04a8000755f68b3180957ca139597d59` |
