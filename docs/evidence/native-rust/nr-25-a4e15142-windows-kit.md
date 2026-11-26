# NR-25 Windows 휴대용 검수 키트 a4e15142

제품 기준 a4e1514265eea5c4f23bafa18b6afa70ef9b081f. 전용 worktree C:/Users/jjome/.codex/worktrees/c923/jueony, codex/jueony-parallel-16-packaging. 소스·엔진·표준 패키저는 고정 기준과 일치했고 기존 stdout 단언은 업무 검수에만 사용했다.

- 2026-11-27 05:00:45 KST에 경쟁 Cargo·Rust·링커가 없는 상태와 가용 메모리 3,269,038,080바이트를 기록했다. 기존 257패치 ccf528d99a449241, Windows GNU Rust 1.93.1 및 동일 Cargo.lock을 사용했다.
- `cargo metadata --format-version 1 --no-deps --locked --offline --manifest-path apps/editor-native/Cargo.toml` 및 `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-4bde1a73/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace` 통과. 릴리스 5분 40초.
- 새 폐기 게시 파일 16개와 ZIP 구성 파일 19개를 각각 SHA-256 대조했다. Poppler는 미동봉이다. 폐기 TEMP·TMP·APPDATA·LOCALAPPDATA에서 제품 CLI로 합성 HWP/HWPX 각 1쪽을 읽었고, HWP에서 내보낸 A4 PDF 한 쪽을 로컬 pdfinfo로 확인했다. 업무 2개의 가져오기, 메시지와 역할, 별도 업무 프로필 및 stdout 경계를 확인했다.
- `Verify-NativeWorkspaceCorpus.ps1 -DocumentCli <폐기 게시 CLI> -DocumentCliSha256 <패키지 CLI SHA> -OutputDirectory <새 경로>`로 합성 결재 제출본과 참조 입력 코퍼스를 확인했다. 별도 37차 HWND·R01 실행은 키트 스모크와 구별된다. 이 키트에서 GUI 기능, 코퍼스의 명명 이력 이동과 재연결, 실제 설치 및 외부 네트워크는 실행하지 않았다.
- 이전 ddb5a56d 키트·원본 등을 포함한 30개 파일과 66b8af9b 준비 스크립트 두 개가 전후 일치했다. 기존 ZIP·준비 출력은 보존했다.

저장소 루트에서 build/nr25/release-a4e15142에 보관한 build.ps1과 check-and-zip.ps1을 새 출력 경로에서 차례로 실행한다. 이후 폐기 게시본 CLI를 코퍼스 검수기에 전달한다.

| 파일 | 바이트 | SHA-256 |
| --- | ---: | --- |
| `kit/Install-NativeEditorPortable.ps1` | 5558 | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 5084 | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 14845 | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 80519 | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | 57745 | d6dac3baa7e2b64ce44cfecb2e7d0c1f2a60c1c8bc2bb89e804ea3a44d2b9293 |
| `kit/package/jueony-doc.exe` | 64688128 | 0a753cc65ee2b1387fde3d6e20de66940a4c30b82eadbdf94de4d7e2f38861ab |
| `kit/package/jueony-editor-native.exe` | 70753280 | 17ec1bba16f3e06c7e825dfa48f6d5847ea28a357e046b2e7a192e1d4e288444 |
| `kit/package/jueony-workspace.exe` | 64313856 | 205a0d2bf9ca29e5d627c9b4c1ca38ca04ba475c80ff82f2f90cd8056d43eec2 |
| `kit/package/LICENSE.txt` | 8289 | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | 484 | bd22590449ac91062f5851e8a144c6cb133080f16f65efe20d0da07e51fd74f1 |
| `kit/package/NATIVE-GIX-NOTICES.md` | 14959 | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | 2926 | f8f4b7263d8bc68ca756dd11a82f9f2cda29b8b4d06d4451991966da21c892fd |
| `kit/package/rhwp-LICENSE.txt` | 1093 | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | 13411 | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | 425661 | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 9899 | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 1055 | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | 79985 | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 4594 | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | 484 | bd22590449ac91062f5851e8a144c6cb133080f16f65efe20d0da07e51fd74f1 |
| `release.log` | 18585 | 76488aff9dfc7b421d0a0c4068741dd3782fbfa1345fcc7803c49b9bd314c443 |
| `zip.log` | 2290 | f83cd7e7c2d99766b7c03efa3ebb0afcca28d237731a1a53bb767e62c3595c4f |
| `corpus.log` | 3299 | dcac9c6a0a64a9303c898419d19b8f7b8f81c4eaf1bffd1cf234add999ccd59c |
| `preserved.log` | 358 | 4b3b110caa231abee5ccb35e1e3499f917efcb923527445012c390ca685d7bc9 |
| `wait.log` | 372 | e0b5ecc6e3c68b6d47eefc6bbe156e8cdee89a76e1197395d509240d1763f2d8 |
| `sample.pdf` | 12165 | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `approval-reference-corpus/corpus.json` | 3299 | dcac9c6a0a64a9303c898419d19b8f7b8f81c4eaf1bffd1cf234add999ccd59c |
| `Jueony-0.1.0-win-x64-portable-a4e15142.zip` | 77365129 | b6800b89dcda22370cc9c6b432ea796977f81bb6fc731a20e2e5d29829088d1d |
| `build.ps1` | 4253 | b05090191752f877c52697ce86b9112c00b4b27211d81169b93f175ca1998866 |
| `check-and-zip.ps1` | 1139 | 4118ef13b5a16d060131551bb02b2afc03252021559cfa30ba81ebe9bff0244b |
