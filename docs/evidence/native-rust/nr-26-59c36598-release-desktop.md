# NR-26 59c36598 정규 릴리스와 Windows 회귀

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

고정 앱 기준은 `59c365985d2779b049e30130741978f34b600f24`다. 정규 빌드는 Git 아카이브의 제품 소스와 기본 Cargo 기능으로 실행한다. Windows 회귀는 같은 기준의 검수용 바이너리를 비활성 데스크톱에서 실행한다. 기능 검수의 입력은 합성 HWP·HWPX다.

## 정규 비테스트 릴리스

`cargo build --release --locked --offline --target x86_64-pc-windows-gnu --jobs 2 --lib --bins`가 종료 코드 0으로 완료됐다. 최적화 프로필을 사용했고 E0599가 발생하지 않았다. 편집기 실행 파일에서 경고 18개가 보고됐다. 릴리스 빌드 로그와 실행 파일 해시는 `build/task17/release-59c36598`에 있다.

| 실행 파일 | SHA-256 |
| --- | --- |
| `jueony-editor-native.exe` | `e7c5aed7be4be51ef042ad6c936da9a72ec226b49e3850569e8bf2f2663e8162` |
| `jueony-doc.exe` | `3a161e4585bfe0d5de91c5b9d0a016d2db9bb3299feb45490f2c92a852764c20` |
| `jueony-workspace.exe` | `1762a81316bb49d9ff2b04bfe96bd6cec23c361b58dd812572984d8809ca9402` |

## 격리 Win32

고정 캐시로 만든 `independent-build/editor-app-tests.exe`의 자식 5개가 모두 종료 코드 0으로 통과했다. HWP·HWPX에서 쪽 경계를 넘는 Shift+화살표, Delete와 Undo 사본의 재열기, 책갈피 추가·이름 변경·삭제와 저장 후 재열기를 검수했다. 강제 복구는 실제 타이머의 초안 저장, 잠긴 저장 거절과 외부 저장 충돌, 작성 프로세스 강제 종료, 다른 업무·프로필의 초안 격리, 시작 복구 및 저장 사본을 확인했다. 외부 변경 사례에서 복구는 외부 편집본 바이트를 그대로 보존했다.

`build/task17/release-59c36598/independent-desktop/agent-children.json`의 SHA-256은 `e394097be098ba733f9590cbf9b0dc4cf54c447f00b2fa8e0afa626441f99321`이다.

## 재현

```powershell
$root = 'build/task17/release-59c36598'
& ./scripts/Verify-NativeReleaseCheckpoint.ps1 `
  -Commit 59c365985d2779b049e30130741978f34b600f24 `
  -ToolsDirectory 'C:/Users/jjome/Documents/work/projects/jueony/jueony/.tools' `
  -OutputDirectory $root
& ./scripts/Verify-NativeAgentChildren.ps1 `
  -TestExecutable "$root/keyboard-build/editor-app-tests.exe" `
  -OutputDirectory "$root/desktop-results" -ReleaseDesktop
```

정규 Cargo와 키보드 실행은 `results.json`, `release-build.log`, `keyboard.log`에 기록한다. 책갈피와 복구의 자식 로그는 `desktop-results`에 기록한다.

한글 2024, 실제 기관 문서, 외부 실계정, 실제 IME·화면 읽기, 물리 장치·인쇄와 최종 출시는 `NOT_RUN`이다.
