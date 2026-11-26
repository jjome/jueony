# NR-25 Windows 휴대용 검수 키트 8db0b5893

2026-11-26 KST. 전용 작업트리 C:/Users/jjome/.codex/worktrees/c923/jueony의 codex/jueony-parallel-16-packaging에서 제품 기준 8db0b589362496b9eae97a7b0ee965a94c011db1을 사용했다. 제품 경로 apps, engine, scripts 및 NATIVE-GIX-NOTICES.md는 기준과 일치한다. 공식 rhwp upstream은 1a76570e833917d15817415a53c09ad61ab3203f, 준비 source ID는 2d33cc40da36477e, 패치는 256개다.

- Rust 1.93.1, 기존 Windows GNU 증분 target과 오프라인 캐시를 재사용했다. cargo metadata --format-version 1 --no-deps --locked --offline을 통과했다. 12:24:57에 가용 메모리 4,799,152,128바이트와 경쟁 Cargo·rustc·ld·lld 부재를 확인한 뒤 시작했다.
- `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-888b4e2b/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace`를 한 번 실행해 4분 53초에 성공했다. 경고는 release.log에 있다.
- Package-NativeEditor.ps1과 New-NativeEditorOfflineKit.ps1로 새 키트를 만들었다. 동봉 설치기로 새 scratch-install에 게시한 16개 파일 이름과 SHA-256이 원본 payload와 일치했다. 스테이징 잔류가 없었고 게시본에 대한 Package-NativeEditor.ps1 -VerifyDirectory도 통과했다. ZIP 내부 19개 파일도 전량 해시가 일치했다. Poppler 경로는 없고 PopplerManifestSha256은 null이다.
- 폐기 게시본 CLI에서 합성 win32-input-field.hwp 및 .hwpx 각각 1쪽을 판독했다. HWP의 PDF 내보내기는 기존 로컬 Poppler pdfinfo에서 A4 595.28 × 841.86pt 한 쪽이었다. D2Coding 미설치 경고와 이전 이모지 겹침 표본과 동일한 PDF 지문을 기록했다. 시각 검수는 수행하지 않았다.
- `scripts/Test-NativeWorkspaceExport.ps1 -Executable <게시본 jueony-workspace.exe>`는 합성 업무 2개의 가져오기와 업무별 메시지·역할 보존, 원본과 분리 프로필 미변경을 확인했다. 출력은 build/rhwp-wrap/nr18-synthetic-export-8bd40a28e3c84debb4e9d4d2eff86d7e에 있다.

저장소 루트에서 새 출력 디렉터리에 build/nr25/release-8db0b5893의 build.ps1 및 check-and-zip.ps1을 순서대로 실행한다. 기존 b52b40691 ZIP SHA-256 3e00c86e53a83b8973fdbc415a8b5cd88b96b0bbf5d067840c44897c5f83a925를 재확인했다. GUI 실행·실제 설치·설정·파일 연결·배포는 검수하지 않았다.

| 산출물 | SHA-256 |
| --- | --- |
| `kit/Install-NativeEditorPortable.ps1` | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539 |
| `kit/package/jueony-doc.exe` | e4c44575719ba6087f8b2b5f4234c489716077df18d74196c7bd9df2eb6a1baa |
| `kit/package/jueony-editor-native.exe` | 5e0e3b90ac852baf9d51e2e6dca7d590a40fa0c0aaac97555592dc8d5957a78a |
| `kit/package/jueony-workspace.exe` | 37c61618047a8cd6bab0984af4062d773625e7d1a3d5ccba3ad21b270d84c148 |
| `kit/package/LICENSE.txt` | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | c449c8c3ebbcd971ef00dd1eb6365162e9ef57fcaa45167864e72b16a8490a44 |
| `kit/package/NATIVE-GIX-NOTICES.md` | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | e457dc9a45801a2c45fea8c7390779dafab03388af78b983000394335864fccf |
| `kit/package/rhwp-LICENSE.txt` | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | c449c8c3ebbcd971ef00dd1eb6365162e9ef57fcaa45167864e72b16a8490a44 |
| `release.log` | e765c70fdb683166f38c62a34bc286298aacb80cae0479fe63dcf8a61b82666d |
| `zip.log` | eaae96e469b3d23f31f1707c29e6a12d652d27f8e317760df20e2ed8df69f57e |
| `wait.log` | 89548c94c3c76e761be351f00ee05bd0ac08d8788f5c068f6d5cb8f3de8268d7 |
| `sample.pdf` | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `Jueony-0.1.0-win-x64-portable-8db0b5893.zip` | 305ea81ad5ff7528763f3d32641fd15f6d5d8b58ffae5386a88b5cebccbf0597 |
| `build.ps1` | 6e894c65c43bc343194617365c6cfa7af64037d00c75f3849f634c7665149660 |
| `check-and-zip.ps1` | cb2d3d4ed8df89e8f37a7872aadda783decc5f301d9ce7775ae351d4b2b9733e |
