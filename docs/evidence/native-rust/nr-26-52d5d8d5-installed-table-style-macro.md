# NR-26 52d5d8d5 Windows 표·스타일·매크로 독립 검수

작업 17 · 2026-11-25 · Windows x64 GNU Rust 1.93.1

제품 기준은 `52d5d8d5b12ee9f84ad47994c47e72da32e0d8f9`다. 고정 Git 아카이브 SHA-256은 `40a5c621a46e144a413349639f8f16d0952d745e5e8b06b61ef440af74edffb8`이다. 이전 독립 기준의 준비 엔진을 전용 경로에 복사했다. 엔진 기준 `1a76570e833917d15817415a53c09ad61ab3203f`, 입력 ID `51a97fdb577378f1`, 준비 매니페스트 SHA-256 `257dce029a660b5349844b5831c5ebdbc6892c6e895764647a9047b38ca35e97`다. 패치 254개 및 두 준비 스크립트의 입력 지문을 대조했다.

## 재현과 범위

로그·실행 파일·영수증은 `build/task17/52d5d8d5/`에 있다. 고정 Rust 1.93.1, LLVM MinGW 및 오프라인 Cargo 캐시로 수행한다. 빌드와 테스트 산출물은 별도 경로를 사용한다.

```powershell
$root = 'build/task17/52d5d8d5'
$common = '--release','--locked','--offline','--target','x86_64-pc-windows-gnu',
  '--jobs','2','--manifest-path',"$root/source/apps/editor-native/Cargo.toml",
  '--target-dir',"$root/cargo-target"
& $fixedCargo build @common --lib --bins
& $fixedCargo test @common --no-run --bin jueony-editor-native `
  --features native-isolated-desktop-tests,model-loopback-tests --message-format=json
```

정규 배포본의 N045 오프라인 설치·열기 및 실제 Win32 메뉴 ID를 확인한다. G040 메뉴는 `Verify-NativeInstalledBookmarkMenu.ps1 -TableConversionMenus`로 조회한다. 실제 N038 시나리오는 `Verify-NativeInstalledRowBreakRecording.ps1`을 빈 폐기 Known Folder에서 호출한다. `narrow-table.hwpx`의 사본과 합성 업무 1·3에서 기록 취소·승인과 소유 프로필을 확인한다. 기능 플래그가 있는 Win32 하니스는 G040 양방향·구분자 3건, G020 1건, N038 1건을 `--exact --test-threads=1 --nocapture`로 실행한다. [설치 재현 계약](nr-25-main-62f0c52a-policy-install.md)

## 정규 Windows 릴리스와 G040 메뉴 등록

기능 플래그 없는 정규 빌드, N045 설치 CLI·GUI와 G040 메뉴 조회가 종료 0이었다. 설치 CLI로 합성 HWP·HWPX 각 2쪽을 검사하고 실제 설치 GUI로 열고 닫았다. 원본·임시 사본과 N045 정책을 보존했다. 두 형식의 실제 메뉴에서 탭 `1754/1755`, 쉼표 `1756/1758`, 세미콜론 `1757/1759`의 양방향 명령을 확인했다.

| 정규 배포 파일과 로그 | SHA-256 |
| --- | --- |
| `jueony-editor-native.exe` | `e5a019a917d502356642ec0d254cc9e555e33c4167a8252115ecc5cda761f351` |
| `jueony-doc.exe` | `073ac350a645e46353ded72471ae802afacb8280a4f24e64102e1afa1a6618b6` |
| `jueony-workspace.exe` | `b939a45c5e6b29e5ee4d01993e86c95955dce0edfed3ccd3450e45d803c58cbd` |
| `package/package.json` | `7f21aeb9247a4cc8f40f74e4734d274cc212fac1e69a769176cdd850eb3b86e3` |
| `release.log` | `ac0ed6b294b8bd9e3da9b9c050ed0dbc38e40ade3f5b148cb642a445689afeb9` |
| `n045-cli.log` | `09e77aca1e060c6e78efe6d2b9d994d9ca71a1f9e0872e9999f769ecaa98585a` |
| `n045-gui.log` | `f6c1e5ad8be17d3013af275d4adde0dd9f16e57d25151fb1d6e27a682b510ae0` |
| `installed-menu.log` | `578ad43c9079add1043705ab0deffc0f11134c2b5a18231ee25ef6b17ec76f1f` |

## 정규 N038 설치 시도의 제한

정규 편집기는 합성 HWPX와 업무의 매크로 목록을 열었고 합성 정의가 표시됐다. 버튼 클릭과 명령 직접 전달을 각각 다른 폐기 프로필에서 실행했다. 두 번 모두 `표 행 나눔 기록 확인` 창을 관찰하지 못해 종료 1이었다. 이 실행으로는 승인 기록 게시, 타 업무 저장 방지, 새 이름 저장·재열기를 판정할 수 없다. 로그 `row-break.log`와 `row-break-retry.log`의 SHA-256은 모두 `f41b39ece49fe4d59fd1e18eae964009b9b4fc6e3d6f0691647b6c96244fbe0e`다.

## 격리 Win32 기능 회귀

같은 제품 아카이브를 기능 플래그로 컴파일한 `editor-app-tests.exe`에서 **최종 표적 5/5 통과**. G040은 양형식에서 탭·쉼표·세미콜론의 양방향 변환, 값 보존, 저장·재열기와 Undo를 확인했다. G020은 Ctrl+2의 양형식 적용, 모달·TSF 상태 차단 및 Undo/Redo·저장 재열기를 확인했다. N038은 합성 HWPX에서 승인·취소, 활성 업무 저장소 기록, Undo·재생을 확인했다. 초기 일괄 실행에서는 N038이 기본 제외됐다. 동일 실행 파일에서 해당 항목을 `--ignored`로 지정한 재실행은 종료 0이었다.

| 하니스 증거 | SHA-256 |
| --- | --- |
| `editor-app-tests.exe` | `116476ecdefe785401a32f247b42be0151dfbf7d0d94bacc4f0131adf8d162e3` |
| `featured.log` | `b6991e2c80a428d343e830f556c975f132b86aaaed3b61f710c0ec1b1b39391c` |
| `featured-result.json` (G040·G020과 N038 초기 기본 제외) | `631a2ec31164090abdd470d96b17c8a11c3d935b151a9487bd9980246d3b1252` |
| `row_break-explicit.log` | `1e2bb10f7e28fa97b9221e705dee24d27083b8207741e18bbaf26693c0e4f02b` |

G040 실제 설치본은 메뉴 등록 수준이다. 설치본 G020 키 동작, N038 설치본 승인 이후 기록 저장과 HWP 재열기는 미확인이다.

## 미실행

실제 사용자 설치·키·문서, 한글 2024, 물리 입력·인쇄, 실계정·기관망, 클린 OS 및 다른 작업의 G060/A051 통합은 범위 밖이다.
