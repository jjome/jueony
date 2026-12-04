# N047 제품 라이선스·제3자 고지 열람과 누락 거절 · 2026-12-04

[진행표](../../native-rust-progress.md) · [범위 결정](n028-n045-n047-scope-20261204.md) · [라이선스 목록](../../06-license-inventory.md)

## 찾은 공백

네이티브 편집기는 `x86_64-pc-windows-gnu`용으로 Rust crate 293개를 링크한다(`cargo metadata --filter-platform`). 그런데 휴대 패키지에는 rhwp·svg2pdf·Gitoxide 고지만 들어 있었고, 200개가 넘는 crate는 이름조차 배포본 고지에 없었다. 앱 안에서 고지를 여는 메뉴도 없었다.

## 바꾼 것

| 부분 | 내용 |
| --- | --- |
| `scripts/render_native_crate_notices.py` | `apps/editor-native/Cargo.lock`과 오프라인 crate 원본에서 `NATIVE-CRATE-NOTICES.md`를 만든다. 잠금 파일의 레지스트리 crate마다 한 행을 두고, 같은 원문은 한 번만 싣는다. Windows 빌드에 없는 crate 11개(libc·rustix 등)는 따로 적는다. `--check`는 파일이 낡았으면 실패한다. |
| `NATIVE-CRATE-NOTICES.md` | crate 293개, 서로 다른 원문 189개. 라이선스 파일이 없는 crate 3개(defmt 0.3.101, zune-core, zune-jpeg)는 Cargo 라이선스 표현을 적는다. |
| `Package-NativeEditor.ps1` | 이 파일을 패키지에 넣는다. 패키지를 만들거나 검사할 때 잠금 파일의 레지스트리 crate 중 고지 행이 없는 것이 있으면 `Crate notice missing for locked package`로 거절한다. |
| 도움말(&H) 메뉴 | Jueony 이용허락, 제3자 소프트웨어 고지, rhwp 엔진, svg2pdf, Rust 구성요소(crate), Rust 표준 라이브러리 고지 여섯 항목. 실행 파일 옆의 설치본 파일을 읽기 전용 창으로 보여 준다. 파일이 없거나 4MB를 넘으면 상태 표시줄에 이유를 알린다. Rust 표준 라이브러리 고지는 HTML을 글자만 남겨 보여 준다. |
| 읽기 전용 글 창 | 긴 글(단축키 일람·한글 명령 대응표·고지)에 세로 스크롤 막대를 붙였다. |
| 오프라인 주소 감사 | 고지 원문 안의 주소 7개(unlicense.org, golang.org, musl·CORE-MATH, GUST·LPPL 글꼴 라이선스)를 참고 주소로 분류했다. |

## 확인

| 확인 | 결과 |
| --- | --- |
| `render_native_crate_notices.py --check` | 최신 |
| `test-package-native-editor.ps1` | PASS. 고지 행 하나를 지우고 매니페스트를 맞춘 패키지를 `Crate notice missing for locked package: windows-sys-…`로 거절 |
| `test-native-editor-offline-endpoints.ps1`, `test-native-editor-institution-kit.ps1` | PASS |
| `test-native-change-impact.ps1` | PASS(새 파일을 패키지 규칙에 연결) |
| 편집기 선별 시험 `n047,document_menu,section_selection,n019,hangul_command`·`story_dialog,…` | 21·19 통과, 0 실패 |
| 실제 패키지(매니페스트 `4b1bd357…336c`)에서 실제 키로 Alt+H → 항목 → Enter | 여섯 창 모두 본문 창 소유, Esc로 복귀. 글자 수 3,801 / 3,069 / 12,712 / 91,054 / 616,753 / 410,810 |

![Rust 구성요소 고지 창](nr-25-n047-license-notices-20261204/crate-notices-viewer.png)

![Rust 표준 라이브러리 고지 창](nr-25-n047-license-notices-20261204/rust-library-viewer.png)

| 기록 | SHA-256 |
| --- | --- |
| 실제 키 열람 기록 | `cb0a8fb4fae5a91ba2b2e6dc82a2dfbe862ee2850ead19be668a6e145d616e05` |
| `NATIVE-CRATE-NOTICES.md` | `d4e3eeb3c3bf9e1a2ea1e89925df5f1a949c87b6d35ae92571dbf490748a380f` |

## 남은 것

- 창이 열리면 포커스가 닫기 단추에 있다. 글을 방향키로 읽으려면 Tab으로 글 칸에 옮겨야 한다. 단축키 일람과 같은 기존 창의 동작이다.
- 이 고지는 법적 검토를 대신하지 않는다. 배포 전 확인 절차는 [라이선스 목록](../../06-license-inventory.md)을 따른다.
