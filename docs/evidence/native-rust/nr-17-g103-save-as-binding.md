# NR-17 G103 데스크톱 출력 형식과 파일 바인딩

기준 `8b06b04652f4c22429a1571f452077825a5a148b`. Windows GNU Rust 1.93.1과 고정 준비 엔진 `51a97fdb577378f1`로 격리 Win32 하니스를 빌드했다. 변경은 시험 코드와 증거에 한정된다.

HWP→HWP, HWP→HWPX, HWPX→HWP, HWPX→HWPX에서 합성 본문을 편집한 뒤 다음을 확인했다.

- 실제 Windows 저장 대화상자의 첫 필터는 현재 바인딩의 형식이었다. 시험 드라이버는 대상 필터와 명시적 확장자를 지정했다. 취소하면 대상이 없고 원본 경로, 창 제목, 형식, 편집 버전과 dirty 상태가 유지됐다.
- 확정 단계의 데스크톱 저장 포트에 이미 존재하는 대상을 주면 `TargetExists`였다. 대상과 원본 바이트, 이름과 바인딩, 편집 내용 및 Undo·Redo를 비교했다. 이 실패 검사는 실제 대화상자에서 파일을 고르는 대신 같은 포트에 선택 경로를 전달한다.
- 실제 대화상자에서 승인하면 출력 이름·확장자가 창 제목과 바인딩에 반영됐다. 새 파일의 형식 시그니처와 재열기 본문을 확인했다. 이후 일반 저장은 새 바인딩을 갱신했고 이전 원본 바이트는 유지됐다.
- 새 바인딩에서 만든 미저장 복구 스냅샷은 출력 형식을 유지했다. 복구본은 파일 경로 없이 열렸고, 일반 저장의 실제 대화상자는 그 형식을 기본으로 제시했다. 별도 경로로 저장한 복구본과 정상 재저장본을 같은 형식으로 재열기했다.

```powershell
& 'build/rhwp-wrap/nr17-g103-8b/harness.exe' --include-ignored --test-threads=1 --nocapture save_as_rebinds_output_and_recovery_format readonly_complex_sources_open_and_save_as loss_notice_explains_the_rejection reserved_textbox_alignment_save_as_refuses_loss
git diff --check
```

총 4개 표적 통과. 네 형식 조합은 한 시험 안에서 실행했다. 읽기 전용 원본, 손실 안내 HWND, G092 예약 정렬의 손실 사본 미생성도 통과했다. 실제 키보드로 확장자를 생략한 입력, 프로세스 종료 후 자동 복구 UI, 브라우저 다운로드는 이 검증에 포함하지 않았다.

실행 로그 `build/rhwp-wrap/nr17-g103-8b/win32.log`의 SHA-256은 `7801640f8659fd3bba43d66667742ab756f45ab1b306eca10add05c0a4ccb227`이다.
