# A042 정규 Windows 설치본의 구역 기본 탭

제품 `27e4b1bc395f93d413b954927884db9b7e19ce8e`, 준비 엔진 `2d33cc40da36477e` 256패치. 기존 작업 17 설치 기록과 편집기·문서 CLI·업무 CLI·두 매니페스트의 SHA-256이 일치했다. 편집기 지문은 `4c0514656cd0c8553c247e59e518e722df84d56cf21a722caf47ef0da52ab670`이다. 빈 폐기용 Windows Known Folder와 합성 두 구역 문서만 사용했다.

**HWP와 HWPX 통과.** 실제 **구역 기본 탭 간격** 메뉴에서 소유자가 일치하는 대화상자를 열었다. 4000을 읽고 6500 입력을 취소한 뒤 다시 열었을 때 4000이었다. 승인 후 대화상자에 6500이 표시됐다. 같은 형식으로 사본을 저장하고 Undo 한 번 후 4000을 확인했다. 두 번째 Undo 뒤에도 값은 4000이었다. 승인본과 Undo본을 설치 편집기에서 각각 재열었고 파일 지문은 유지됐다. 원본 지문, 인접 구역의 4000, 두 구역의 명시 왼쪽 탭 위치 및 채움, 본문을 대조했다. 명시 탭 위치는 두 구역 모두 저장 기준 2배 스케일 20000이었다. HWP 저장값의 XML 점검에는 설치 CLI가 만든 별도 검사 사본을 사용했다.

| 형식 | 원본 SHA-256 | 승인 사본 SHA-256 | Undo 사본 SHA-256 |
|---|---|---|---|
| HWP | `9da969dc0081f52d7d1b82a3615b51d108fa46f5a7d7d170203ef74c1029d4e1` | `fdf41ae7f064d972b81fbd015efc2ad458e5bbe977dc04042bdbfda5ec363a78` | `1e12534eca3cd66ec922c786d3078f3fa26d39a487b88fafcce07b33779e5ad0` |
| HWPX | `3b7abf847af9e7fcae60573fb0541b518d55420a94a6c399cfe45dd2e2a76b68` | `b7e0d391f65a05983cbfa30bcd5a2d9e9ef029fd3d992ff0ff888479e06febc4` | `2f91db1d316e9a1731bdf22a3e5238f2777d4de792528432c640457dc1164843` |

재현은 빈 폐기 프로필에서 `./docs/evidence/native-rust/a042-installed-27e4b1bc.ps1 -InstalledManifest <작업 17의 build/task17/27e4b1bc/installed.json>`으로 실행한다. 종료 코드 0. 처음에는 Undo 메뉴 활성화 상태를 기록 유무로 해석했고, HWPX XML의 직접 tabItem과 switch case를 같은 스케일로 읽어 검사기가 실패했다. 최종 검사는 실제 Undo를 실행하고 XML의 직접 또는 default tabItem을 비교한다. 새 빌드·설치, 화면 픽셀 계측, 물리 입력은 미실행이다.
