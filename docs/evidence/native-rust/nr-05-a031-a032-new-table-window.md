# NR-05 A031/A032 새 표와 셀 편집의 Windows 왕복

기준 `4f3c55fd97e8dcee1dfb147f1d4cc7c6734b7eab`. 기존 [새 A4 문서 검수](nr-08-nr-26-authoring-pair.md), [Windows 셀 입력 검수](nr-04-cell-input-window.md), `insert_table_dialog.rs`의 모달 검사를 이어 같은 새 문서에서 생성과 셀 편집을 대조한다.

격리 Win32에서 빈 HWP와 HWPX를 따로 생성·저장·열고 각각 자연 쪽 경계를 넘긴다. 실제 **표 만들기** 메뉴에 취소와 2×3·80mm 승인을 제출한다. 다음 쪽의 셀을 클릭하고 Windows 문자 메시지로 한글과 비 BMP 문자를 넣는다. 편집기의 원문과 TSF 스테이징을 대조한 뒤 실제 편집기의 셀 교체 진입점에 범위를 전달한다. 잘못된 개정, 다른 셀, UTF-8 문자 내부 범위는 거절되고 정확한 범위만 바뀌어야 한다.

실제 Undo/Redo 메뉴를 호출하고 각 상태를 합성 HWP 및 HWPX로 저장해 다시 연다. 첫 쪽에는 표가 없고 둘째 쪽에만 같은 주소의 2×3 표가 있어야 한다. 여섯 셀 주소, 대상·이웃 셀·본문 및 교체 전 보존 사본의 바이트를 검사한다.

```powershell
cargo test --release --locked --offline -j 1 --config profile.release.opt-level=0 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a031-a032/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run
```

생성된 테스트 바이너리에서 `a031_a032_new_table_and_cell_roundtrip_from_the_win32_menu --test-threads=1 --nocapture`를 실행한다. OS 두벌식 조합, 한컴 한글 2024, 전체 검사 모음은 이 표적의 범위 밖이다.

Windows GNU에서 준비 엔진 2d33cc40da36477e와 패치 256개의 이름·해시를 대조하고 작업트리 안의 오프라인 캐시를 사용했다. 실행 전 build/rhwp-wrap/a031-a032/env.ps1로 도구, 캐시와 폐기 프로필을 설정했다. 최종 빌드, HWP/HWPX 왕복, 기존 owned_modal_accepts_only_valid_values_and_handles_native_cancel_keys --ignored 모두 종료 0.

- 양형식 Win32 로그 build/rhwp-wrap/a031-a032/isolated-win32-retry.log, SHA-256 9ed6c92347e6706c33bdcf2d03458b47c789ce3be57379df4e49a72c4d045e18
- 기존 입력·취소 키 모달 로그 build/rhwp-wrap/a031-a032/owned-modal.log, SHA-256 06e63620fd5a7569820e6d752523b4fbba1616ced1c7b0d57d8faa148370b83f
- 테스트 바이너리 SHA-256 7c38b5279a09e7d5a73c9ade54a27e19038babf236162badba494b5c74fa1abd

첫 실행은 HWP가 통과한 뒤 창 파괴가 남긴 WM_QUIT로 HWPX 모달을 중단했다. 하니스가 한 창에서 서로 다른 새 문서 두 개를 열도록 고친 뒤 두 형식이 통과했다. 이 후보의 변경은 테스트와 근거 문서다.
