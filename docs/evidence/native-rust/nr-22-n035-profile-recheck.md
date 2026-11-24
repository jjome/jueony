# NR-22 N035 — 연결 원문 재개 검증과 프로필 경계

기준 `04aab35521a0d90daa69c49c2e2b9a48471ba3d6`이다. 연결 HWP/HWPX의 전경 검색과 승인에서 기존 업무 ID·상태 개정 번호에 정규화된 업무 저장소 디렉터리도 결합한다. 프로필이 다르면 원문 읽기나 승인 창을 호출하기 전에 거절한다. 같은 프로필에서도 기존 연결 범위, 개정 번호, 원문 SHA 검사를 계속 적용한다.

폐기 프로필에 명시적으로 연결한 로컬 사본만 시험한다. 이전 SHA 기록은 시험 전용 JSON에 남기고, 저장소와 인용 세션을 다시 연 뒤 명시 검색에서 나온 SHA와 비교한다. 이 기록에는 발췌가 없으며 제품 색인에서 읽지 않는다. 재개 시 같은 경로라 하더라도 실제 원문을 먼저 읽어 해시·추출한 결과만 인용한다. 삭제된 파일은 제외되고 유효한 파일을 다시 추가하면 원래 선택 순서로 돌아온다. 제품은 기존 전경 세션 색인을 사용하며 프로필에 영구 본문·색인이나 새 백그라운드 스캔을 추가하지 않았다.

## 재현

Windows GNU Rust 1.93.1, 고정 엔진 및 로컬 캐시와 폐기 테스트 프로필을 사용한다.

```powershell
cargo test --locked --offline --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native `
  --features native-isolated-desktop-tests,model-loopback-tests `
  linked_restart_rechecks_selected_local_copies_and_profile_before_approval `
  -- --nocapture --test-threads=1
```

## 실행 결과

Windows 앱 바이너리 표적 시험 5개가 통과했다. 서로 다른 폐기 프로필에 같은 업무 ID, 폴더 ID, 상태 개정 번호를 만든 뒤 잘못된 프로필에서 원문 읽기 0회와 인용 승인 미호출을 확인했다. 명시 경로 두 개 중 변경 1개, 삭제 1개를 재개 시 SHA 기록과 대조했다. 새 세션에서 옛 인용은 불가했고, 유효한 재추가 파일만 선택한 뒤 새 원문에 대한 명시 승인이 가능했다. 실제 Win32 시험은 연결 원본 교체, 인용 취소와 N037의 승인 2건·차단 8건을 확인했다.

합성 초기 파일 합계 20,844바이트의 단일 표본에서 최초 검색 29,878 µs, 동일 세션 검색 1,362 µs, 저장소 재개 후 검색 25,890 µs였다. 각각 선택 원문 읽기 시도 2회다. 재개 표본에는 변경 파일 1개와 삭제 파일 1개가 포함되어 최초 검색과 입력이 다르다. 대용량 처리량, 프로세스 자체를 종료한 뒤 GUI를 다시 여는 흐름, 장기 색인 성능은 검증하지 않았다. 영구 캐시를 채택하려면 저장된 원문뿐 아니라 출처 범위와 캐시 내용의 무결성·한도도 검증해야 한다.

| 로그 (`build/nr22-recheck`) | SHA-256 |
| --- | --- |
| `linked_restart_rechecks_selected_local_copies_and_profile_before_approval.log` | `7751772234dfe811f4d80d1f6fa500efec0e40bddf4509914877d4d735c6e7a2` |
| `linked_native_refresh_withdraws_and_restores_in_selection_order.log` | `7d8c2532645f91c4224f82ea656a51eb760ce99abe39c7472c11f87b4087c97f` |
| `native_linked_reference_refresh_dispatch.log` | `3b4f0ba7e7b6c97c45bb7de092ceb71a23c4a9edbe6ef1402b03ba9b7d774539` |
| `native_reference_content_remains_data_under_institution_policy.log` | `eb234e9dd57b35d2d0cd9e07c3d95e5a0cd28896dcf8318b42aa25d62d91d92c` |
| `approved_workspace_source_is_rechecked_for_external_changes.log` | `9976703e36678164d60038291e4f4ee0e4312807e5aa7f4e800a8bf5c39f3d01` |
