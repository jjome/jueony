# NR-25 Windows 휴대용 검수 키트 a43c59f9

제품 기준 a43c59f9de66905978dd4c00499b63926e5df096. 전용 worktree C:/Users/jjome/.codex/worktrees/c923/jueony, codex/jueony-parallel-16-packaging. 제품과 표준 패키저가 고정 소스와 일치하며 기존 stdout 단언만 업무 검수에 사용했다.

2026-11-27 08:50:55 KST, 경쟁 프로세스 부재 및 가용 3,324,825,600바이트에서 시작했다. Windows GNU Rust 1.93.1, 기존 257패치 엔진 ccf528d99a449241과 동일 lock, 기존 release target을 재사용했다. upstream 1a76570e833917d15817415a53c09ad61ab3203f, 준비 매니페스트 SHA-256 d6dac3baa7e2b64ce44cfecb2e7d0c1f2a60c1c8bc2bb89e804ea3a44d2b9293.

- `cargo metadata --format-version 1 --no-deps --locked --offline --manifest-path apps/editor-native/Cargo.toml`과 `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-4bde1a73/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace` 통과. 릴리스 7분, 전체 종료 0.
- 표준 패키저와 휴대용 설치기의 폐기 게시본 16개를 원본 payload와 SHA-256 대조했다. 게시 검증기 통과 및 스테이징 잔류 없음. 실제 ZIP 엔트리 19개와 키트의 파일 SHA가 일치했고 압축 해제 크기 합계는 201,015,899바이트였다. Poppler 미동봉이다.
- 폐기 TEMP·TMP·APPDATA·LOCALAPPDATA에서 제품 CLI가 합성 HWP·HWPX 각 1쪽을 읽었다. HWP에서 내보낸 PDF는 로컬 pdfinfo에서 A4 595.28 × 841.86pt 1쪽이다. 업무 2개 가져오기, 승인된 stdout, 메시지·역할의 업무별 귀속과 분리 프로필을 검증했다. 합성 업무 원본은 a8c9de70f3106e27da226af5ae7d9579d40707b288a5c0c6e00013c69f0f8d65이다.
- 이전 e2b459cd ZIP·키트·코퍼스·시료 등을 포함한 36개 파일 크기와 해시가 빌드 전후 일치했다. 이번 ZIP에서는 개별 50차 GUI 기능, 실제 설치, 실제 사용자 프로필, 외부 연결 및 원격 작업을 수행하지 않았다.

저장소 루트에서 build/nr25/release-a43c59f9의 build.ps1과 check-and-zip.ps1을 새 출력 경로에서 순서대로 실행한다. 로그는 같은 경로에 있다. 보존 목록은 build/nr25/prep-c6fb942e/preserved-inputs.json이다.

| 파일 | 바이트 | SHA-256 |
| --- | ---: | --- |
| `kit/Install-NativeEditorPortable.ps1` | 5558 | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 5084 | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 14845 | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 80519 | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | 57745 | d6dac3baa7e2b64ce44cfecb2e7d0c1f2a60c1c8bc2bb89e804ea3a44d2b9293 |
| `kit/package/jueony-doc.exe` | 64855040 | 695655bc74a5f00662e1d9ff6ecef2cca296fde5bbfb60da629ceb9a64a250a6 |
| `kit/package/jueony-editor-native.exe` | 70953984 | fbdd2541c54aa3006e298b6c2cb8865072c7db3deb117b3deec1822373959a01 |
| `kit/package/jueony-workspace.exe` | 64480768 | 99febbe953e2d3f7a24cb7067d08d1367086b75a7ddfb059ccc6430ab1a58cfd |
| `kit/package/LICENSE.txt` | 8289 | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | 484 | c8ffdbb47a9fd17da94bc09383ec88adaf3d01740a0cacd58ea2e1e6ae2349f9 |
| `kit/package/NATIVE-GIX-NOTICES.md` | 14959 | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | 2926 | 01ff774064cb4f7bc2d4e8b232c5d2ac7ddda08cee5b71ff03a98c0f0e0b710d |
| `kit/package/rhwp-LICENSE.txt` | 1093 | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | 13411 | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | 425661 | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 9899 | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 1055 | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | 79985 | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 4594 | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | 484 | c8ffdbb47a9fd17da94bc09383ec88adaf3d01740a0cacd58ea2e1e6ae2349f9 |
| `release.log` | 18585 | 917fb2d783158a3449108e5fd8f196416832ce8d861333bee5d0e52c42b26a71 |
| `zip.log` | 2290 | 6f3b9c73a398b3c87ffa58776dd15bc459c64cf4f229e259e0d59b1e4e5d1316 |
| `preserved.log` | 54 | a1cbe94b34126c956992066f1f9635ef561da14b912464e2af1af3836fa48c09 |
| `wait.log` | 62 | e64161490b939cef09053797f4576078a6f01fa80ec9ef2725fbf21f049f2d9f |
| `sample.pdf` | 12165 | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `Jueony-0.1.0-win-x64-portable-a43c59f9.zip` | 77515068 | f95a849e1e0729c5c7c768d05665042fcf5223b38ada51e8ed00e6ae4e9bae63 |
| `build.ps1` | 4253 | 47a5703e39140ab815dad1c567d36a22b003dd39fa8ecebb2a84b29a5cf21be9 |
| `check-and-zip.ps1` | 1139 | f8dbb64a2875b80dbba2e3dd205881d7c8fec070bdd79434c50222091cf526dc |
