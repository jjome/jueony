# Windows 편집기 강제 종료와 복구 검증

이 문서는 테스트 전용 [recovery_process_test.rs](../src/recovery_process_test.rs)와 대응한다. 실제 Win32 편집기 창에 넣은 한글과 이모지가 자동 복구 파일에 게시된 뒤, 다른 편집기 프로세스의 시작 대화상자를 통해 복원되는지 확인한다. [자동 복구](auto_recovery.md) · [시작 복구 대화상자](recovery_prompt.md)

## 검증 계약

| 단계 | 확인 항목 |
| --- | --- |
| 합성 입력 | HWP·HWPX마다 별도로 만든 임시 프로필, 최초 복구 목록이 비어 있음, 존재하는 원본 파일의 바이트를 기록함 |
| 실제 창 편집 | Jueony 창을 만들고 UTF-16 `WM_CHAR` 메시지를 해당 창에 보내며 확정한 한글·이모지와 미저장 상태를 확인함 |
| 실제 타이머와 게시 | 창의 메시지 루프를 처리하고 실제 1초 `WM_TIMER`로 자동 복구를 진행함. 짧은 유휴 기간을 거쳐 형식과 본문이 올바른 초안 한 건이 디스크에 게시되면 부모에게 알림 |
| 강제 종료 | 부모는 직접 생성한 편집기 자식 `Child` 핸들로 프로세스를 종료하고 종료 상태를 확인함 |
| 다음 편집기에서 복구 | 새 편집기 자식의 GUI 스레드, HWND 소유 관계, 복구 대화상자 제목과 선택 버튼을 확인한 뒤 그 대화상자에 `IDYES`를 보냄 |
| 내용과 보존 | 복구 문서가 제목 없는 미저장 상태이며 한글·이모지와 원래 형식이 유지되는지 확인함. 복구 목록의 같은 초안을 다시 열 수 있고 합성 원본 파일의 바이트가 그대로임을 확인함 |

테스트는 생성한 임시 폴더를 프로필 seam에 전달한다. 각 대기에는 제한 시간을 두고, 실패 시 부모가 보관한 테스트 자식 핸들만 정리한다. 확정 입력을 해당 창의 메시지로 전달하며 운영체제 IME 조합 실험은 별도 검증 범위다. 대화형 Windows 데스크톱이 필요해서 기본 회귀 실행에서는 이 항목을 건너뛴다.

```powershell
# 기존 Windows GNU 도구 설정에서 실행
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml `
  --bin jueony-editor-native -- `
  --exact window::recovery_process_test::forced_editor_exit_restores_both_native_formats `
  --ignored --nocapture
```
