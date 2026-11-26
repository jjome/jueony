# NR-25 Windows 휴대용 검수 키트 ff812573

2026-11-26 KST. 제품 기준 ff812573d3b6a96bac2ac266e7f66f6feb5811e6, 전용 worktree C:/Users/jjome/.codex/worktrees/c923/jueony, 브랜치 codex/jueony-parallel-16-packaging. apps, engine 및 표준 패키징 스크립트를 기준과 대조했다. 유일한 scripts 차이는 검수 전용 stdout 단언 Test-NativeWorkspaceExport.ps1의 기존 76aab8cd30d3b66a952de8fc4f3b422f942ff2ef다.

- 준비 엔진 2d33cc40da36477e의 256패치와 동일 Cargo.lock, Windows GNU Rust 1.93.1 전용 오프라인 캐시를 재사용했다. 21:30:44에 rustc가 관측됐고, 21:31:29에 경쟁 Cargo·rustc·링커 부재 및 4,111,089,664바이트 가용을 확인한 뒤 시작했다.
- `cargo metadata --format-version 1 --no-deps --locked --offline --manifest-path apps/editor-native/Cargo.toml`과 `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-888b4e2b/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace` 통과. 릴리스 6분 41초.
- Package-NativeEditor.ps1 및 New-NativeEditorOfflineKit.ps1을 사용했다. 폐기 게시 파일 16개 및 ZIP 내부 파일 19개의 SHA가 각각 원본과 일치했다. 스테이징 잔류 없음과 게시 경로 검증기 통과를 확인했다. Poppler는 미동봉이다.
- 프로세스에만 TEMP·TMP·APPDATA·LOCALAPPDATA를 새 폐기 경로로 지정했다. 게시본 CLI는 합성 HWP 및 HWPX 각각 한 쪽을 읽었고, HWP → PDF는 로컬 pdfinfo에서 A4 한 쪽이었다. D2Coding 부재 경고가 있었고 시각 출력은 검증하지 않았다. 업무 검수는 합성 업무 2개, 승인된 stdout 범위, 메시지·역할 귀속 및 분리 프로필을 확인했다. 업무 로그의 입력 SHA 및 출력 경로는 release.log에 있다.
- 이전 3d9665aef ZIP·매니페스트·영수증과 두 합성 원본, 잠금·준비 엔진 매니페스트의 전후 SHA가 일치했다. 임시 환경 디렉터리에 검수 후 남은 파일이 없었다. 실제 설치, 레지스트리, 서명, 외부 업로드 및 GUI 실행은 없었다.

저장소 루트에서 build/nr25/release-ff812573의 build.ps1과 check-and-zip.ps1을 새 출력 경로로 복사한 뒤 위 폐기 환경에서 차례대로 실행한다. 같은 위치에 영수증, 원시 로그 및 전후 입력 대조가 있다.

| 산출물 | SHA-256 |
| --- | --- |
| `kit/Install-NativeEditorPortable.ps1` | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539 |
| `kit/package/jueony-doc.exe` | db004c7ac6a09ec0dd0dbecec6b86c41088666357bf49e5f671897f9eceaab47 |
| `kit/package/jueony-editor-native.exe` | 3c87e00ed411cced671fa3625073061ccf91ddb0d0a6e20a02daf7fe6c98e528 |
| `kit/package/jueony-workspace.exe` | 8bd291c01fefad24a11014986b6412a67ee6b40ecddafe44b58b3e802ec9aa61 |
| `kit/package/LICENSE.txt` | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | 94a3518653501db7a78989f4e79a856af72f0c954acd76489b10520cb35d009f |
| `kit/package/NATIVE-GIX-NOTICES.md` | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | 6b14b690753edeb1facd3147f716fe5fdff9735f3a4dafa4ba0f7a06174df894 |
| `kit/package/rhwp-LICENSE.txt` | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | 94a3518653501db7a78989f4e79a856af72f0c954acd76489b10520cb35d009f |
| `release.log` | 0b835fd78ed3ad6cd5b18bd0b55989e2a6d2d88c5e3bce27c02076558dce8125 |
| `zip.log` | 3ff2ae300a44d207412e1a74036673823908bc58cb38ec99529093779961d39b |
| `wait.log` | 3529c25a6d21c9c16e5fc4a7ee8d1172207f3b6001ef5e43b5104f3d26d75559 |
| `input-hashes.log` | 3aa25eeeed1f12bf5a3a777215e6f9480dd95e5b7604e481668625544e847a02 |
| `sample.pdf` | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `Jueony-0.1.0-win-x64-portable-ff812573.zip` | 339f7d360eb4c463ffbd298e3eb68dab75d727ca669b27bd3c2a997dfa1dd57f |
| `build.ps1` | 848ec2ade23b5af12c644fb0900c0b7b2867f83a206ec3bfb0fe8ceb3d3c489e |
| `check-and-zip.ps1` | fec58676eac3412f37adec6cf20d4bc10810d024cb8cb83f308e9209b39cf2a6 |
