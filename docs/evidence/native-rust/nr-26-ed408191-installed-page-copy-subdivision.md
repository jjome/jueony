# NR-26 ed408191 정규 설치 G060·A051·N004 검수

작업 17 · 2026-11-25 · Windows x64 GNU Rust 1.93.1

제품 기준 `ed408191e9856f8cebb44af3d5c635f0199f882c`의 고정 Git 아카이브 SHA-256은 `94d5efe1f4aa8189c575e191b05818e842802b003e16f783dbe082aad9e47e98`이다. 기존 준비 엔진 `51a97fdb577378f1`과 오프라인 Cargo 캐시를 전용 경로에 복사했다. 엔진 기준 `1a76570e833917d15817415a53c09ad61ab3203f`의 패치 254개 이름·SHA-256 및 두 빌드 스크립트의 입력 지문을 대조했다. 준비 매니페스트 SHA-256은 `257dce029a660b5349844b5831c5ebdbc6892c6e895764647a9047b38ca35e97`이다.

## 재현

```powershell
$run = 'build/task17/ed408191'
& $fixedCargo build --release --locked --offline --target x86_64-pc-windows-gnu `
  --jobs 2 --manifest-path "$run/source/apps/editor-native/Cargo.toml" `
  --target-dir "$run/cargo-target" --lib --bins
& ./scripts/Verify-NativeInstalledBookmarkMenu.ps1 @menuArgs `
  -DocumentApprovalMenus -BookmarkDeleteMenu -PrimarySplitMenu `
  -PageCopyAndCellSubdivision -SaveAndReopenCopies
```

패키지는 고정 소스의 `Package-NativeEditor.ps1 -IncludeCommandLine -IncludeWorkspaceCommandLine`으로 만든다. N045는 합성 정책과 폐기 Known Folder, 메뉴 검수는 해당 정규 설치 편집기의 해시 및 고정 아카이브의 합성 HWP·HWPX를 사용한다. [N045 재현 계약](nr-25-main-62f0c52a-policy-install.md)

## 정규 설치 결과

Windows 정규 릴리스와 N045 CLI·GUI, 메뉴·새 이름 저장 실행기가 모두 종료 0이었다. 합성 HWP 및 HWPX에서 네이티브 최상위 메뉴와 명령 ID를 각각 확인했다.

| 기능 | 실제 등록 |
| --- | --- |
| G060 | **편집**, `1621`, 현재 쪽 본문 텍스트 복사 (앱 전용) |
| A051 | **편집**, `1780`, 셀을 지정한 행·열로 나누기… |
| N004 | **AI**, `1615`, OpenAI 가로 병합 셀 문구 교체 제안… |

A051의 1×2·2×1·2×2는 같은 명령의 입력이다. 설치 창 조회 범위는 명령 등록이다. 고정 소스에서 A051은 HWPX 편집만 지원한다. 양형식의 일반 문서 사본은 실제 Shell 새 이름 저장 창에서 저장했다. 설치 CLI의 형식과 2쪽이 입력과 일치했고 설치 GUI로 다시 열어 종료 0을 확인했다. 재열기 전후 저장 사본 해시 및 원본·입력 사본 해시를 대조했다. 별도 기능 플래그 하니스는 이 작업에서 빌드하거나 실행하지 않았다.

| `build/task17/ed408191/` 증거 | SHA-256 |
| --- | --- |
| 정규 설치 편집기 | `c9a48813362a37370a6b06a37ac81f0f277964195814add45b3161ff2cfbb496` |
| 정규 설치 문서 CLI | `79028feb423d15eaf0c666cd9f7b07018990392d55eed5bf29a2cb83f034a570` |
| 정규 설치 업무 CLI | `421505c773ef010413d367091cf3600034bf926edc4a9edf3eadac4ebdce735d` |
| `package/package.json` | `d26c4e5085dde28cb793112b707bc333c814134c1079f469ed98600ae7b5c9cc` |
| `release.log` | `91dd0b01951fff1baa47893d050324b7671df2d57ea22d37ac09c29c518146d0` |
| `n045-cli.log` | `fa5e5d401f8a71f0946f6910d2dce58d120331ee2c3065bb84226b78eb64b193` |
| `n045-gui.log` | `893c80cc6e0c4f063499cd06b004b5295baf0f2039f9c7251093e8908bc5920a` |
| `installed-menu.log` | `3dd9819b64651d767d3256f22b75bd1801c69b46974b5ce0b9b3f66f997219d6` |

## 미실행

G060의 앱 전용 텍스트 전달 및 A051 세 조합의 편집 완료는 메뉴 조회와 별도다. N004는 정규 설치창의 메뉴만 조회하며 모델 전송을 수행하지 않는다. N038 정상 게시, 한글 2024, 클린 Windows, 실제 계정·기관망, 물리 입력·인쇄는 `NOT_RUN`이다. [N038 프로필 제약](nr-26-332ca5c7-n038-profile-gate.md)
