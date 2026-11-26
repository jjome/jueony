# NR-25 Windows 휴대용 검수 키트 7942101f

제품 기준 7942101f465ceb94173dd0b8ee363cae49786e65. 전용 작업트리 C:/Users/jjome/.codex/worktrees/c923/jueony, codex/jueony-parallel-16-packaging. 제품 경로와 표준 패키저는 기준과 일치한다. Test-NativeWorkspaceExport.ps1의 기존 stdout 검수 단언만 전용 브랜치에서 사용했다. 이전 4bde1a73 근거는 병합에서 전용 원본을 보존했다.

2026-11-27 01:52:19 KST, 경쟁 Cargo·Rust·링커가 없고 가용 4,500,791,296바이트인 상태에서 시작했다. 준비 엔진 ccf528d99a449241의 257패치, 동일 Cargo.lock, Windows GNU Rust 1.93.1을 사용했다. 이전 4bde1a73의 257패치 target을 Cargo로 증분 갱신했다.

`cargo metadata --format-version 1 --no-deps --locked --offline --manifest-path apps/editor-native/Cargo.toml`과 `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-4bde1a73/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace` 통과. 릴리스 4분 49초.

- 표준 패키저와 휴대용 설치기의 새 폐기 게시 파일 16개를 검증했다. ZIP 내부 19개 전량이 키트와 SHA-256 일치했다. Poppler 미동봉이다.
- 폐기 TEMP·TMP·APPDATA·LOCALAPPDATA에서 게시 CLI로 합성 HWP·HWPX 각 한 쪽을 판독했다. HWP에서 내보낸 PDF는 로컬 pdfinfo에서 A4 595.28 × 841.86pt 한 쪽이었다. 시각 검수는 하지 않았다.
- 합성 업무 2개의 가져오기와 승인 stdout, 메시지·역할 귀속, 원본과 분리 프로필 보존이 통과했다. 기존 두 키트·합성 원본·잠금 등 준비된 55개 파일 크기·지문이 시작 전과 종료 뒤 모두 일치했다.
- 실제 설치·레지스트리·GUI 실행·실제 프로필·외부 연결은 수행하지 않았다. #13의 DOCX 7·8 검수는 이 결과 범위 밖이다.

재현은 저장소 루트에서 build/nr25/release-7942101f의 build.ps1, check-and-zip.ps1 순서다. 프로세스에만 폐기 환경을 지정한다. 같은 경로에 원시 로그와 영수증이 있으며, 55개 보존 지문은 build/nr25/prep-next-257/preserved-inputs.json에 있다.

로컬 main의 `build/nr25/release-7942101f`에도 ZIP과 `package.json`, `native-build.json`을 복사했다. 복사 전후 세 파일의 SHA-256과 ZIP의 19개 항목을 다시 확인했다. 빌드 스크립트와 원시 로그는 전용 작업트리에 있다.

| 파일 | 바이트 | SHA-256 |
| --- | ---: | --- |
| `kit/Install-NativeEditorPortable.ps1` | 5558 | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 5084 | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 14845 | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 80519 | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | 57745 | d6dac3baa7e2b64ce44cfecb2e7d0c1f2a60c1c8bc2bb89e804ea3a44d2b9293 |
| `kit/package/jueony-doc.exe` | 64615936 | cfa1ccb51f6a81f55718e5932b6f1c821ab5dd8b78f1bc2e4eac1b16aa7438aa |
| `kit/package/jueony-editor-native.exe` | 70454272 | 864703fe9b3559bea32273058e9875c0702450f9102c9ebdbe607a79675f991b |
| `kit/package/jueony-workspace.exe` | 64242688 | cf9bde0de35e347aa44c62078b0a93d99c47c2f665a4c2d237759ac4be6765a9 |
| `kit/package/LICENSE.txt` | 8289 | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | 484 | 19292dee63fda85840f6d48412e8f894bd782655d5e848c968809876b430b517 |
| `kit/package/NATIVE-GIX-NOTICES.md` | 14959 | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | 2926 | e070193f6647d1e2c3f646f4136c95b12027f1f85d5e9df1cd7c2c54dfd16fbc |
| `kit/package/rhwp-LICENSE.txt` | 1093 | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | 13411 | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | 425661 | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 9899 | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 1055 | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | 79985 | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 4594 | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | 484 | 19292dee63fda85840f6d48412e8f894bd782655d5e848c968809876b430b517 |
| `release.log` | 18585 | 3b1777bb8983fd3010b2ba9749e53ffbed3d257ba96133c5d500c6f1932a8ac2 |
| `zip.log` | 2290 | eb6a45bcbe95050e4a21f2fb286751a921909718e57e526951fe7d69b1020e96 |
| `preserved.log` | 54 | f7ac780e4fe3633314d8dd53c2b39b39926b39a05c025b3b2b92fad8282429c7 |
| `wait.log` | 129 | 8790f1d46f9b8f80df0589608fbc0c1e4b40b388fb7ccab329ac81a32c24f0bb |
| `sample.pdf` | 12165 | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `Jueony-0.1.0-win-x64-portable-7942101f.zip` | 77187428 | 07c6f5062f4e315c333f269ee832ba78bbcfc71f2e3c2718776956aa8e2901a3 |
| `build.ps1` | 4251 | 8cb0db67d2546b8feb012c29a7966467919e26808097b9f0283a1113685799e4 |
| `check-and-zip.ps1` | 1137 | 42ee1055ddbfb87e386cbc117c6c8096ee5df3a84a847bf65ca686614646c4df |
