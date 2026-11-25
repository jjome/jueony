# NR-25 21a9bf25 Windows 오프라인 키트

제품 21a9bf250189bd623e97e98426e72cc5ee5cd8a7. 이전 빌드와 동일한 Cargo.lock SHA-256 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 및 rhwp 2d33cc40da36477e(256패치) 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539를 대조했다.

전용 888b4e2b target·cargo-home을 재사용했다. 다른 빌드 종료 후 Windows GNU `cargo build --release --locked --offline --jobs 1`로 GUI·문서 CLI·업무 CLI를 빌드했다. Cargo 출력에서 이력 어댑터와 앱만 재컴파일됐고 3분 16초에 완료됐다. 최신 영수증, 페이로드, 키트 및 로그는 `build/nr25/release-21a9bf25` 아래에 있다. 이전 키트의 매니페스트 SHA-256 af81d7839ba7cca22f442e15294d7cd0f59cf6063edd331f162998e61ea8b9f8이 보존됐다.

| 자산 | SHA-256 |
| --- | --- |
| jueony-editor-native.exe | 51d5fc0609dcf8ec1175ef275adec1eec2c57464c9ee3daa05ad8288c96190c0 |
| jueony-doc.exe | 7e78223fa0ca52fc56f09e60a99f7efdb241baf2a772ab4edb171ebabc33e4ed |
| jueony-workspace.exe | 9eb866c614086acd2a6da551540832e7ec8907c05093dd81959605a38b05c40d |
| NATIVE-GIX-NOTICES.md | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| package.json | b0bbb9d052ccaa384c46dcd0b5c0993e1580ce66102034c0dcb4863fe94a9cd6 |

`build.ps1`은 정규 빌드·키트 생성·폐기 경로 설치를 순서대로 실행한다. 부분 설치 폴더 보존 및 재시도 PASS, 검증기로 설치 전체 페이로드 확인. 설치본 문서 CLI의 inspect가 합성 HWP와 HWPX에서 각각 1쪽을 보고했다. 설치본 업무 CLI의 --help와 `scripts/Test-NativeWorkspaceExport.ps1 -Executable $installedWorkspaceExe`가 통과했다. 합성 업무 2개를 폐기 경로에서 가져오고 검사했다. 실행 근거 `release.log`, `workspace-smoke.log`.

정규 GUI는 링크와 설치 해시까지 확인했다. 폐기용 Known Folder를 확인하지 못해 GUI 기동과 앱 내 Git 이력 실행은 미검증이다. 기존 사용자 설치, 프로필, 파일 연결에는 변경이 없다.

키트와 빌드 영수증은 주 작업 폴더의 `build/nr25/release-21a9bf25`에도 복사했다. 복사본을 키트의 패키지 검증기로 검사해 위 `package.json` SHA-256과 전체 페이로드의 일치를 다시 확인했다.
