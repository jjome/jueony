# NR-06 Windows 파일 대화상자 연결 검증

2026-11-23 · Windows x64 GNU · Rust/Cargo 1.93.1 · 개발 빌드

```powershell
pwsh -NoProfile -File scripts/Build-RhwpWrap.ps1 -Component Editor -Action Test -Offline -IncludeIgnored
```

통합 테스트 32개가 통과했다. `build/rhwp-wrap/test-editor-file-dialog.log`의 SHA-256은 `9eaa21e14203fe11fa0d4c893a4b410940f75bd09c4aa123aecaa20258ef1bd2`다. 단축키를 Windows 열기·저장 대화상자와 현재 문서 바인딩에 연결했다. HWP/HWPX 절대 경로 확인, 기존 파일을 새 대상에서 거절, 실패한 열기에서 진행 중 편집 보존, 다른 이름 저장이 충돌할 때 원래 파일 바인딩과 대상 파일 보존을 검증했다.

별도의 모달 종료 실험에서는 자동 취소가 되지 않아 해당 실험 프로세스를 종료했다. 이 기록은 입력 장치로 파일을 선택하거나 취소하는 Windows 대화상자 전체 흐름의 완료 증거로 사용하지 않는다. [파일 대화상자 책임](../../../apps/editor-native/.dosa/file_dialog.md) · [작업표](../../native-rust-progress.md#nr-06)
