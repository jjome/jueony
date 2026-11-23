# NR-06 Windows 파일 대화상자 연결 검증

2026-11-23 · Windows x64 GNU · Rust/Cargo 1.93.1 · 개발 빌드

```powershell
pwsh -NoProfile -File scripts/Build-RhwpWrap.ps1 -Component Editor -Action Test -Offline -IncludeIgnored
```

통합 테스트 32개가 통과했다. `build/rhwp-wrap/test-editor-file-dialog.log`의 SHA-256은 `9eaa21e14203fe11fa0d4c893a4b410940f75bd09c4aa123aecaa20258ef1bd2`다. 단축키를 Windows 열기·저장 대화상자와 현재 문서 바인딩에 연결했다. HWP/HWPX 절대 경로 확인, 기존 파일을 새 대상에서 거절, 실패한 열기에서 진행 중 편집 보존, 다른 이름 저장이 충돌할 때 원래 파일 바인딩과 대상 파일 보존을 검증했다.

별도의 모달 종료 실험에서는 자동 취소가 되지 않아 해당 실험 프로세스를 종료했다. 이 기록은 입력 장치로 파일을 선택하거나 취소하는 Windows 대화상자 전체 흐름의 완료 증거로 사용하지 않는다. [파일 대화상자 책임](../../../apps/editor-native/.dosa/file_dialog.md) · [작업표](../../native-rust-progress.md#nr-06)

이후 같은 Windows 대화상자 구현으로 제한 시간과 독립 자식 프로세스를 둔 검증을 실행했다. 열기·저장 대화상자 각각에서 모달 취소가 `None`을 반환했고, 임시 폴더의 절대 HWPX 경로를 선택할 수 있었다. 저장 대상으로 경로를 고르는 단계에서는 파일이 생성되지 않았다. 기존 경로 검사 2개와 이 모달 검사 1개 모두 통과했다. 별도 Windows 테스트 로그 SHA-256은 `a4e9cbbe4e5ad9a95696f76ed7d9d410df80e978ea95aa06df2c71db2b1e115d`다. [모달 검증 코드](../../../apps/editor-native/src/file_dialog/modal_test.rs)

별개의 Windows 프로세스 2개에서 공개 Jueony 라이브러리를 실행했다. 작성 프로세스가 한글 본문과 2×2 표를 실제 HWP·HWPX로 저장하고 종료했다. 새 프로세스에서 두 파일의 본문, 한글 셀과 빈 이웃 셀, A4 치수(0.1 mm 이내), 새 문서 버전과 기존 경로의 새 저장 거절을 확인했다. 두 형식 모두 저장된 원본 바이트가 유지됐다. `build/rhwp-wrap/file-restart-probe/test.log`의 SHA-256은 `123ec09410b58cdc95fbe42893f8742f112ee1ab355e720aa5f62e005ca86856`이다. 편집 중 크래시의 복구와 복합 형식 예외는 NR-17에서 추적한다. [프로세스 재시작 검증](../../../apps/editor-native/tests/native_file_restart.rs)
