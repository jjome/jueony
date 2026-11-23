# NR-04 문단과 실행 취소의 창 입력 연결

2026-11-23 · Windows x64 GNU · Rust/Cargo 1.93.1 · 개발 빌드

```powershell
pwsh -NoProfile -File scripts/Build-RhwpWrap.ps1 -Component Editor -Action Test -Offline -IncludeIgnored
```

통합 검증 34개가 통과했다. 실제 Win32 창에 확정 문자와 Enter 메시지를 보내 한글·이모지와 다음 문단을 렌더링했다. 문단 시작의 Backspace와 실행 취소·다시 실행의 연결은 미리보기에서 검증했다. `Ctrl+Z`, `Ctrl+Y`, `Ctrl+Shift+Z`를 편집기의 이력 호출에 연결했다.

로그 `build/rhwp-wrap/test-editor-multiline.log`의 SHA-256은 `f1514c9f924c116ddd1e72db132954052460196aa745bafa2ffb09c68da6d6e0`다. 이 검사는 Win32의 확정 문자와 본문 편집 흐름을 다룬다. 키보드로 실제 두벌식 조합을 입력하는 검사와 화면 캐럿·범위 선택은 추가 단계다. [미리보기 계약](../../../apps/editor-native/.dosa/preview.md) · [창 입력](../../../apps/editor-native/.dosa/window.md)
