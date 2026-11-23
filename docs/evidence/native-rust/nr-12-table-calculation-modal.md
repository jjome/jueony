# NR-12 G122 Win32 표 계산 승인

main `f71f6bae`를 작업 브랜치에 반영한 로컬 기준은 `efd2449542e1d70b77a5d03d7ddf1eebfac045a4`다. 병합 시 main의 문단·구역 탭 명령 ID를 유지하고 기존 정수·날짜 메뉴를 뒤에 배치했다.

일반 표 셀 하나에 커서를 놓고 **편집 → 표 계산**을 열면 실제 Win32 모달에서 수식을 입력한다. **미리 보기**는 소수 2자리 결과를 보여 주고 원본에는 쓰지 않는다. 미리 보기 이후 수식이 달라지면 다시 미리 봐야 한다. 적용 직전에 문서 버전, 쪽, 셀 및 텍스트 선택과 표시된 결과를 재확인한다. 승인된 결과는 기존 수동 계산 포트를 거쳐 셀 텍스트로 한 번 기록된다.

격리 Win32 모달 검사 1건이 통과했다. HWP·HWPX 두 형식의 적용 및 선택 변경 거절까지 네 시나리오를 실행했다. 기존 정수·날짜 및 Win32 메뉴 ID 회귀 5건도 통과했다. 미리 본 후 수정한 수식의 적용 거절, 단일 Undo/Redo, 실제 파일 저장과 재열기, 입력·주변 셀 보존을 검사한다. 전용 테스트 프로세스는 소유 창을 없애고 원래 데스크톱으로 돌아간다. Windows가 격리 데스크톱을 사용 중으로 보고하면 남은 핸들은 테스트 프로세스가 종료될 때 해제된다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native --features native-isolated-desktop-tests -- --ignored native_table_calculation_modal_round_trip
```

Windows GNU Rust 1.93.1 캐시 빌드 및 검사 로그는 `build/rhwp-wrap/table-spans-cached/VerifyCalculationModalWorker.ps1`, `win32_table_calculation_worker.log`, `win32_table_calculation_worker_desktop.log`에 있다. 격리 데스크톱을 생성할 수 있는 Windows 사용자 세션에서 모달 검사를 실행한다.
