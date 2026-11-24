# d7ca0929 네이티브 Windows 통합

전용 ref는 `codex/jueony-02-integrate-20261124-2329`다. `d7ca0929`에 네 기능 후보 `99caed5a`를 병합(`ad28dd33`)하고, G117 `a4dd0bf2` 및 빈 구역 삭제 `3f4154f4`를 각각 `e7084202`, `1c38acf2`로 적용했다. 두 메뉴가 1592를 공유해 기존 기본 글머리표를 1592로 유지하고 빈 구역 삭제를 1593으로 옮겼다. 검증 제품 SHA는 `e8ccd09ff8e18231fc709191527709ebcbb9bdb5`다.

## 격리 Windows

`native-isolated-desktop-tests,model-loopback-tests`를 켠 테스트에서 28개 필터로 **38건 통과, 실패 0건**이었다. 별도 도메인·검색 테스트 **7건 통과**다.

| 범위 | 결과 |
| --- | --- |
| G117 및 기존 PNG/HTML | HWND Ctrl+X, HWP/HWPX 본문·동일 셀의 게시 실패 및 원문·선택·리비전 보존, 동일 형식 재열기, 단일 Undo/Redo. 오래된 선택/리비전과 지원 밖 기울임 거절. PNG 게시 확인, HTML 실패 및 기존 본문·셀 붙여넣기도 통과. |
| 기본 글머리표·구역 | Win32 ID 1592/1593 등록, 기본 글머리표와 기존 번호 복제. HWP/HWPX 빈 구역 승인·취소, 앞뒤 쪽의 렌더 구조, 원래 파일 바이트, 같은 형식 재열기와 Undo 확인. 구역 설정·배경·머리말·책갈피가 안전 조건에 맞지 않을 때 도메인 거절. |
| 머리말·누름틀 | 양형식 재시작에서 선택 방향·캐럿과 원래 소유자 복원. 기존 모달, 각주 선택·본문 복귀, 탭 및 원본 보호. |
| N045·자료·검색 | 합성 WinHTTP의 기관 정책과 자료 승인, 정확한 발췌, 질문 검색, 연결 자료 갱신 및 합성 파일 붙여넣기. 코퍼스 6건에서 답 있는 문항 Top 1 14/18, 최신 4/4, 이전 3/3, 무답 오탐 0/4. |
| 책갈피 | 출시 A018과 기존 내부 승인, A019 별도 이름 변경 승인·취소·원본 보호, 기존 본문 재작성. |

## 재현

Windows GNU Rust 1.93.1, LLVM-MinGW 및 준비 엔진 `51a97fdb577378f1`을 사용했다. 준비 매니페스트의 패치 254개 이름과 SHA-256이 기준과 일치한다. 출력은 `build/rhwp-wrap/integrate-2329`이며 각 필터에 폐기 프로필을 배정했다. `build-featured.ps1`, `run-win32.ps1`, `run-domain.ps1`에 실행 옵션과 필터가 있다.

```powershell
$common = '--release','--offline','--locked','--target','x86_64-pc-windows-gnu',
  '--jobs','2','--manifest-path','apps/editor-native/Cargo.toml',
  '--target-dir','build/rhwp-wrap/integrate-2329/target'
& $fixedCargo build @common --lib --bins
& $fixedCargo test @common --all-targets --no-fail-fast -- --test-threads=1
```

정규 Windows 릴리스가 종료 0이었다. `jueony-editor-native.exe`, `jueony-doc.exe`, `jueony-workspace.exe`가 생성됐다.

전체 오프라인 Cargo도 종료 0이었다. 상위 57개 타깃에서 431건 통과, 실패 0건, 기본 제외 28건이다. 타깃별 최종 요약은 `cargo-targets.json`에 있다.

| 로그 | SHA-256 |
| --- | --- |
| `win32-status.log` | `cc37f5094cef75fe3a8d95ae4a47c2f42735fdcf3eb16ac47f0eecc9b89aa436` |
| `domain.log` | `f6b33390989b67a6dd9d42c17613303cc0cc465d2fce741e6fd4f418116f236d` |
| `release.log` | `3be11ae3999206505e0ee5cb485dba1e65caee82e9317f6d517badd4f6fd1254` |
| `cargo-all.log` | `03405d51fa66a8664358d20c3a27ff9714755a2490161e71361502b0f0e17469` |

실제 OS 클립보드는 이전 독립 창 스테이션의 `CreateWindowStationW: 0x80070005 (ACCESS_DENIED)`로 미실행이다. 그림·텍스트와 파일 자료는 합성 게시 및 로컬 HGLOBAL을 사용했다. 실제 사용자 프로필·키, 물리 입력, 실제 외부 공급자는 사용하지 않았다. PDF·DOCX·XLSX 혼합 검사는 작업 03의 별도 재검증 범위다.
