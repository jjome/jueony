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

## 미실행

실제 사용자 설치·키·문서, 한글 2024, 물리 입력·인쇄, 실계정·기관망, 클린 OS 및 다른 작업의 G060/A051 통합은 범위 밖이다.
