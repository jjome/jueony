# NR-09 같은 쪽 페이지 트리 재사용 합류 검증

제품 커밋은 `dc3e58bfbe5e90a05f5361f03a35634f62bace7d`이며, `19d99f26a5498d9c74a5a5b30e03a3af06d3f37b`에서 main에 합류했다. 아래 실행은 제품 커밋을 직접 체크아웃한 지정 worktree에서 수행했다. 증거 문서의 부모인 `ecc61876304b3bccbbe067909da69bd469b7811e`까지 앱과 엔진 디렉터리의 파일 차이는 없었다.

## Windows release와 전체 Cargo

Rust 1.93.1 및 Windows x64 GNU 타깃, 잠금 파일과 준비 엔진 `51a97fdb577378f1`(254개 패치)을 사용했다. Windows 비활성 데스크톱과 worktree 안의 테스트 프로필에서 검사했다.

```powershell
cargo build --manifest-path apps/editor-native/Cargo.toml --offline --locked --release --target x86_64-pc-windows-gnu --lib --bins
cargo test --manifest-path apps/editor-native/Cargo.toml --offline --locked --release --target x86_64-pc-windows-gnu --all-targets --no-fail-fast -- --test-threads=1
```

일반 release 빌드는 종료 코드 0이었다. 전체 Cargo 첫 실행은 WinRT PDF 래스터 검사가 실패하고 편집기 테스트 프로세스가 `0xc0000005 / STATUS_ACCESS_VIOLATION`으로 종료됐다. 원인은 확정하지 않았다. 같은 바이너리를 새 비활성 데스크톱에서 실행해 PDF 단독 검사 1건과 앱 기본 검사 161건이 정상 종료했다. 이후 동일 전체 Cargo 명령은 **47개 타깃, 367통과·0실패·26무시, 종료 코드 0**이었다.

## 무효화와 두 형식의 픽셀

제품 바이너리 기반 Win32 대상 검사 8건과, 제품 라이브러리에 별도 링크한 HWP/HWPX 페이지 투영·리비전 검사 2건이 통과했다. 같은 쪽과 새 쪽, 오래된 리비전 거부, Undo/Redo를 확인했다. 실제 Direct2D HWND 타깃 재생성 전후의 픽셀 표본 2,902개가 일치했다.

일반 합성 HWP/HWPX 여섯 문서 쌍에서 실제 HWND와 동일 계측 바이너리를 사용했다. 끔·켬·켬·끔 네 실행의 입력 지문 6개와 전체 클라이언트 RGB·선택·캐럿 기록 54개가 모두 일치했다. 실행별 CPU 사용률은 10.19%, 9.49%, 6.23%, 6.72%였다. 각 조건은 워밍업 뒤 다섯 번 측정했다. 같은 쪽 편집→프레임 p50은 교차 12쌍 모두 감소했고, 부하가 비슷한 뒤쪽 여섯 쌍에서는 30.76–46.19% 감소했다. 측정 대상은 해당 합성 문서와 자동화 입력이다. 외부 문서와 물리 IME는 미실행이다.

## 산출물 식별

제품 로그는 지정 worktree의 `build/rhwp-wrap/nr-09-task-12/product-ffd607f4`, 계측 로그는 같은 루트의 `integrated-window-6eb5e951073446aa92f871bb3f660fb0`에 보관했다. 계측 바이너리와 하니스는 제품 커밋과 분리했다.

| 산출물 | SHA-256 |
| --- | --- |
| 일반 제품 `jueony-editor-native.exe` | `c34b664783d3881a346c788bdb7a10ce9bc4f705e85d3bebfa0dc32b0bd4ca0b` |
| `cargo-build-ffd607f4.log` | `5e50006cf5d3a09a731d2de0a9e6936314768ff990b64882fd3f694594681e07` |
| 첫 `cargo-test.log` | `b426b27735054135d2b51abb8faaa5f368a9274d7922054fc09b217ad00e01d9` |
| 정상 종료 `cargo-test-retry.log` | `5459598da033c351b4c2f2f295a6b7f6ca59bfe6c19d83bff18c094f99c1ffb6` |
| `pdf-only.log` | `4438bb8908541814311aeaee488774a11a34b6c0866c7465081581c6bb2b1c68` |
| `app-retry.log` | `c585bd3f9cb55ea5e05eba8d8859ba09948baae837624f5f8ec8ae0786389ded` |
| `projection.log` | `a7b585629a48791fdbec4d3285fb60bac8317819ca653637aab28ac9516d6349` |
| `targeted.log` | `827c7be60a21a8653e975610c740c6bb007ae77bfd22fd4e015619ece29c8b28` |
| 계측 `current-page-window.exe` | `5f0bf5272067680993fa2ca67c72d6213d6e4437b76f4cce83c85c6a78b5ad3b` |
| `corpus-launch.log` | `b0c6bdae50972694075b268f31002aa859ac678dfd5e44268580692b6349a862` |
