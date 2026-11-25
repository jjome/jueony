# NR-25/26 27e4b1bc 정규 설치 B178 사각형

작업 17 · 2026-11-25 · Windows x64

제품 `27e4b1bc395f93d413b954927884db9b7e19ce8e`, 트리 `1b741abc49abac690e51fd08c284228f7f60a728`, 준비 엔진 `2d33cc40da36477e`(256패치). `39b0cc1cb662daae2a0fc42a70d5aa9a419fb2e5` 인계 지문을 대조한 후 공식 오프라인 키트로 작업 17의 `build/task17/27e4b1bc/install-17/Jueony-0.1.0-win-x64`에 설치했다. 설치 실행 파일 3종도 키트 지문과 같았다. [사전 검수 범위](nr-25-27e4b1bc-b178-installed-preflight.md)

| 파일 | SHA-256 |
| --- | --- |
| 제품 소스 아카이브 | `23c001175467822e973e9ae966bf5760c94e85f86cd13a9839b9b5b661bba7b6` |
| 패키지 매니페스트 | `317b6830fdb4bd1b0135902db1bb7784f96776862a27d97999198e693e87b277` |
| 엔진 매니페스트 | `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539` |
| `jueony-editor-native.exe` | `4c0514656cd0c8553c247e59e518e722df84d56cf21a722caf47ef0da52ab670` |
| `jueony-doc.exe` | `7b58e919b88faee1f86e49c5b2fb5e54035ee18a904715b4e0a2c4430d1b0e72` |
| `jueony-workspace.exe` | `6b6d3ecc2f887c78f52650c63d26eeae39a5a30813535ed181006de8ee7995bc` |

**HWP·HWPX 모두 통과.** 각 형식은 별도 폐기 Known Folder에서 실행했다. 원본 사각형 7200×3600 HWPUNIT의 P키 속성 필드 `610`에서 너비 7500과 높이 3900을 각각 독립적으로 입력했다. 취소 후 다시 열린 속성은 각 축에서 원래 값이었다. 승인 후 한 축만 바뀌었다. 같은 형식의 승인 사본과 Undo 한 번을 실행한 사본을 저장했다. 각 사본을 실제 GUI에서 열고 P키로 치수를 다시 확인했다. 저장 구조에서 반대 축, 위치·채움·선, 인접 텍스트가 보존됐고, 재열기 전후 사본과 입력의 해시도 같았다. HWP는 설치 CLI로 합성 입력 및 구조 대조용 별도 HWPX를 만들었고, 정규 GUI 저장·재열기는 HWP였다.

| 검수 | 승인 사본 SHA-256 | Undo 사본 SHA-256 |
| --- | --- | --- |
| HWP 너비 | `999f077589071d2c2a79be534a330eb0b1d6448be3c4ebb645d00bdb90402ebe` | `6763e346628c2b5e80fa45ed4f84e5bd3a7b3b86e0b40df8b87498208cfa7949` |
| HWP 높이 | `efb6a73fa97dbbe3ab292e32bc57c0524592b79ae9a2ebe79926f90e87f28cb1` | 같은 HWP Undo 지문 |
| HWPX 너비 | `c00d4e8cc6353dbccacaa13e6a776cf7c6d4a238899310f320ed13d44e28d15` | `15e3c7d9b82079ad67d1d452473a7a4dd490f7a08aee1db53594222ec8de5d99` |
| HWPX 높이 | `d4ca67b35abf572ca794e45980c7008b40b5cbe53f499bf768ef7f65f0f5d5ef` | 같은 HWPX Undo 지문 |

HWP 입력 SHA-256은 `f7c75bf98388a7b36ac7480d8b836a1056d3ab9f2fea793600e7b732541fe47c`, HWPX는 `89f1f24160ba93f1590f3dfc8e2b8a2f1010f95653ad2154001fccb76adcd084`다. 최종 두 실행의 PowerShell과 모든 편집기는 종료 코드 `0`이었다. 초기 HWPX 실행은 Undo 직후 P창을 다시 여는 시점에 검사 타임아웃으로 종료 코드 `1`이었고, 생성한 편집기만 정리했다. 초기 편집기 자체 종료 코드는 별도로 기록하지 않았다. 초기 입력 해시는 위 HWPX와 같다. 최종 실행은 Undo 뒤 정규 저장·재열기에서 원래 값을 확인한다.

재현은 `Verify-NativeInstalledRectangleAxis.ps1 -Hwp:$hwp`에 `build/task17/27e4b1bc/source`와 `installed.json`의 설치 경로·GUI/문서 CLI 지문, 새 스크래치를 지정한다. 로그는 동일 폴더에 있다.

| 로그 | SHA-256 |
| --- | --- |
| `b178-hwp.log` | `c0d842bcd07a6cc9d334c08a29ea4ac6292544ff317d85dae7dfc2bb28342ad4` |
| `b178-hwpx-retry.log` | `deec011cec5975cb376f716ae23a6606ee416fbb9e7786fd35866cbc726e53a6` |
| 초기 `b178-hwpx.log` | `9a0e956c273827e7243f02f342fbff605fd3459c49b02c3bd3fcb03012040d48` |

새 빌드, 운영 서비스, 사용자 프로필, 물리 입력 및 한글 2024는 이번 검수에서 미실행이다.
