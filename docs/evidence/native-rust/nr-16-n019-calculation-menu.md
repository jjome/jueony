# NR-16 N019 표 계산 메뉴의 업무 보호 상태

기준 `b6fc20211ed8ececaee71ca6320b36e654f50e53`. N019 기능 문서의 이전 Chrome 표 계산 메뉴는 유효한 셀과 본문 비활성 조건을 비교했다. 네이티브는 편집 메뉴의 표 계산 명령 1070을 `WM_COMMAND`로 받아 기존 계산 대화상자를 연다. `WM_INITMENUPOPUP`의 메뉴 표시가 셀 문맥만 확인하고, 실행 단계는 업무 문서 보호도 확인한다는 차이를 수정했다.

표 계산 메뉴는 기존 계산 대상과 실행 단계의 업무 문서 보호 조건을 모두 통과할 때만 켜진다. 계산 로직, 모달, 저장과 Undo 계약은 기존 코드를 따른다. 독립 한글의 단축키·리본·문맥 메뉴 비교는 대기 중이다.

## 재현

전체 제품의 기존 G122 격리 회귀에 합성 HWP/HWPX의 본문 비활성, 쓰기 가능 셀 활성, 잠근 셀 비활성, 직접 명령 거절과 잠금 해제 후 활성 검사를 추가했다.

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native native_g122_calculation_menu_formats_and_late_source_guard -- --ignored
```

`build/nr16-n019/repro.ps1`는 전체 제품 링크를 생략하는 표적이다. 현재 소스에서 메뉴 구현과 보호 함수, 변경한 활성 판정문을 사용하고 별도 작업트리의 Windows GNU 캐시로 합성 문서와 보호 저장소를 구성한다. 별도 실제 HWND/HMENU의 Win32 메시지를 사용하면서 셀·본문 전환과 명령 디스패치는 작은 하니스에서 제어한다. 전체 제품의 계산 모달·물리 키 입력 대신 기존 [G122 실제 모달 근거](nr-12-g122-manual-calculation-source-guard.md)를 별도로 참고한다.

표적 Windows GNU 타입 검사와 git diff 검사가 통과했다. 두 번의 링크 대기 총 30개 표본에서 경쟁 편집기 컴파일이 관측되어 새 실행 파일은 링크하지 않았다. 새 HWP/HWPX HMENU 실행과 수정한 전체 G122 회귀는 미실행이다.

| 로컬 산출물 | SHA-256 |
| --- | --- |
| build/nr16-n019/probe.rs | cb0eb02be41037dba7ff64d8d5af7cc938b3a33c714d876d5ac70652d60a29a1 |
| build/nr16-n019/link-preflight.log | 2a5173b82fe5b09fbb8210dfb6c0fec586b111ae55592abdfdccf0e3fbbd4de8 |

## c17c25907 캐시 표적 실행

제품 후보 `c17c259077c7c9a6460b8497314f5bec3d4ebada`를 그대로 사용했다. 최초 하니스는 `install_document_menu`가 돌려주는 최근 문서 하위 메뉴를 메뉴 바로 해석해 `GetMenuState`에서 실패했다. 하니스에서 `GetMenu(hwnd)`로 실제 메뉴 바를 읽도록 한 번 보완했다. 가용 4,105,344 KiB와 경쟁 링크 0개에서 수정한 하니스만 링크했다.

격리 Win32 HWND/HMENU에서 HWP와 HWPX 모두 본문 비활성, 편집 가능 셀 활성, 보호 셀 비활성·명령 거절, 보호 해제 후 재활성을 통과했다. 기존 캐시의 계산 서비스에서 `12.00`, 이웃 셀, 원본 바이트 보존을 함께 확인했다. 종료 코드는 0이다. 이 실행은 현재 소스의 메뉴 구현·활성 판정과 보호 함수를 포함한 소형 표적이다. 수정한 전체 제품의 G122 모달·저장·Undo 회귀와 독립 한글 비교는 별도다.

| `build/nr16-n019` 산출물 | SHA-256 |
| --- | --- |
| `probe.exe` | `a40f76f45b95bc02940ac369a12af91fd4709eaf2c6d22503b749567e36fbe3c` |
| `probe.rs` | `c21e3a4fe2010c20935ed40083dd5bb3a4efdc646f6b1e9d8b5c57c9643cb4e7` |
| `run.log` | `1a055275ea57b68a3e18e484f0d7f689fa24b5effcfe270ce6d78a9833cadaff` |
| `first-run.log` | `9897235f90eb2c3e0949810f85bc1e4c063e62de1c9f212c2dd3b88cbf691f37` |
| `release-followup-preflight.log` | `87bac5807df800fa4627dd930c448da76290529b0a1107b3fef2834d2ed05224` |
