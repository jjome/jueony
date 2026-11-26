# NR-25 Windows 휴대용 검수 키트 3d9665aef

2026-11-26 KST. 제품 기준 3d9665aef45ec630011b00b7ab1af358b18b8d13. 전용 worktree C:/Users/jjome/.codex/worktrees/c923/jueony, codex/jueony-parallel-16-packaging. 제품 apps, engine, 배포 scripts 및 NATIVE-GIX-NOTICES.md는 고정 기준과 일치했다. 유일한 scripts 차이는 검수에만 실행한 Test-NativeWorkspaceExport.ps1의 기존 stdout 회귀 76aab8cd30d3b66a952de8fc4f3b422f942ff2ef다.

- Windows GNU Rust 1.93.1, 준비 엔진 2d33cc40da36477e의 256패치와 기존 전용 캐시를 사용했다. 20:13:07에 가용 메모리 4,288,360,448바이트 및 경쟁 링크 부재를 확인했다.
- `cargo metadata --format-version 1 --no-deps --locked --offline --manifest-path apps/editor-native/Cargo.toml`과 `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-888b4e2b/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace` 통과. 릴리스는 4분 53초였다.
- Package-NativeEditor.ps1과 New-NativeEditorOfflineKit.ps1을 사용했다. 동봉 설치기의 폐기 게시본 16개와 ZIP 19개 파일은 각각 기존 payload와 키트의 SHA에 일치했다. 스테이징 잔류 없음 및 게시 경로 검증을 확인했다. Poppler 미동봉이다.
- 게시본 CLI의 HWP/HWPX 합성 판독 각 1쪽과 HWP → A4 PDF 한 쪽을 확인했다. pdfinfo는 기존 로컬 Poppler를 사용했다. D2Coding 부재 경고가 있었고 시각 검수는 수행하지 않았다.
- 게시본 jueony-workspace.exe의 합성 업무 2개 가져오기에서 승인된 요약만 출력되고 import stdout이 비었으며, 메시지·역할 귀속, 원본과 분리 프로필 보존이 통과했다. 검수 출력은 build/rhwp-wrap/nr18-synthetic-export-7cf3141c06844fd3baba5ebe93436c5e에 있다.
- 이전 8b7a9784 ZIP과 매니페스트, 2개 합성 원본 문서, 잠금과 준비 엔진 매니페스트의 전후 SHA가 일치했다. 실제 설치·서명·업로드·사용자 프로필 및 GUI 기능별 실행은 미실행이다.

저장소 루트에서 새 출력의 build.ps1과 check-and-zip.ps1을 순서대로 실행한다. 스크립트, 입출력 SHA와 원시 로그는 build/nr25/release-3d9665aef에 있다.

| 산출물 | SHA-256 |
| --- | --- |
| `kit/Install-NativeEditorPortable.ps1` | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539 |
| `kit/package/jueony-doc.exe` | b171ca6b6889926e292f365ab8e71e0def56b7e2d9ef7818262dcc8e638d8822 |
| `kit/package/jueony-editor-native.exe` | fca9c02440e3e25afcc3e87869aa9cfe24558ca5a07a89501d8b08fa9157389f |
| `kit/package/jueony-workspace.exe` | 175577bef4d78446c47cbb053694b141494307986536e683251501999330414d |
| `kit/package/LICENSE.txt` | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | 08d27d53e721559c450a9c4322ec5f7b4f0e500a47efd63920030277b13f63dd |
| `kit/package/NATIVE-GIX-NOTICES.md` | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | e614e1ff5181317d686dffece1da399aae613372aeddf2aff785da1e7b121253 |
| `kit/package/rhwp-LICENSE.txt` | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | 08d27d53e721559c450a9c4322ec5f7b4f0e500a47efd63920030277b13f63dd |
| `release.log` | af6fb4d52da22b0a2a3fefa8e3b52f7e057b68cb3c0d678f4f55c85e9b0894e4 |
| `zip.log` | b1751b61b232dc3fe002aa7487b71e3bdc1c57e390386a3764ebd280ce0475ed |
| `wait.log` | 021d66a775cf19bb6ab8f1d8c5587b778361359f92ebde7b2c457d1626de9b44 |
| `input-hashes.log` | 61f821e3b73c5b17d84573e84245515bbb5eb59210a2f5c6d4278164319ae0ba |
| `sample.pdf` | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `Jueony-0.1.0-win-x64-portable-3d9665aef.zip` | a888ea083ffcdfbfe366e0152bc92597afdb741b03a63f2269f7f548469c5901 |
| `build.ps1` | 74d4e150c5ddbd7bea05914ff1a4524ba4980a387720a47f938a8f31d1c25484 |
| `check-and-zip.ps1` | de3c42c0a9f83eb697b516cdc7a0afbcc16b954ee696f131489f862f13d3d530 |
