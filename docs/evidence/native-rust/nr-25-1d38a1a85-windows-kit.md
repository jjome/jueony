# NR-25 Windows 휴대용 검수 키트 1d38a1a85

2026-11-26 KST. 제품 기준 1d38a1a8553f84c5ca2931646d34a47a693a7a29. 전용 작업트리 C:/Users/jjome/.codex/worktrees/c923/jueony의 codex/jueony-parallel-16-packaging에서 제품 경로 apps, engine, scripts, NATIVE-GIX-NOTICES.md를 기준과 대조했다. 준비 rhwp upstream 1a76570e833917d15817415a53c09ad61ab3203f, source ID 2d33cc40da36477e, 256패치다.

- Rust 1.93.1 Windows GNU와 기존 전용 오프라인 캐시를 사용했다. cargo metadata --no-deps --locked --offline이 통과했다. 13:02:35에 4,818,354,176바이트 가용 및 경쟁 Cargo·rustc·ld·lld 없음 확인 뒤 시작했다.
- `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-888b4e2b/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace` 종료 0, 4분 27초. 경고는 release.log에 남겼다.
- 기존 Package-NativeEditor.ps1과 New-NativeEditorOfflineKit.ps1로 새 키트를 생성했다. 동봉 설치기로 새 scratch-install에 게시한 파일 16개의 이름과 SHA가 원본 package와 일치했다. 스테이징 잔류가 없고 게시본 검증기가 통과했다. ZIP 파일 19개의 SHA도 각각 원본 키트와 일치했다. Poppler는 미동봉이다.
- 게시본 CLI에서 합성 win32-input-field.hwp 및 .hwpx 각 1쪽 판독. HWP PDF 내보내기는 로컬 Poppler pdfinfo에서 A4 595.28 × 841.86pt 한 쪽이었다. D2Coding 부재 경고가 있었고 PDF는 이전 이모지 겹침 표본과 동일 지문이다. 시각 검수는 반복하지 않았다.
- 게시본 jueony-workspace.exe로 scripts/Test-NativeWorkspaceExport.ps1 통과. 합성 업무 두 개, 메시지와 역할 귀속, 원본과 분리 프로필 보존을 확인했다. 업무 시험 출력은 build/rhwp-wrap/nr18-synthetic-export-7968aa68ab8543f9bd1435e671c1e281이다.

재현은 저장소 루트에서 새 출력 경로의 build.ps1과 check-and-zip.ps1을 차례대로 실행한다. 두 스크립트 및 로그는 build/nr25/release-1d38a1a85에 있다. 이전 8db0b5893 ZIP SHA-256 305ea81ad5ff7528763f3d32641fd15f6d5d8b58ffae5386a88b5cebccbf0597을 재확인했다. 실제 설치·GUI·사용자 프로필·외부 배포는 미실행이다.

| 산출물 | SHA-256 |
| --- | --- |
| `kit/Install-NativeEditorPortable.ps1` | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539 |
| `kit/package/jueony-doc.exe` | d7a4b0d3441573eed048c904e9e275212dd601ce2568e7e2f86372ccdd5a3a69 |
| `kit/package/jueony-editor-native.exe` | 90b5a2eff306353b173e89628d486d965812453a34d5cfd90f8cf30fc0f389bc |
| `kit/package/jueony-workspace.exe` | bfbf604368f507b5bcaef85c0b59de5d6c8002d10e2d77267dd8343508d8aba4 |
| `kit/package/LICENSE.txt` | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | fd3cc4ba437c92b30b2d8fab5a7bf864dd985841684f7bae51bba713e6139e73 |
| `kit/package/NATIVE-GIX-NOTICES.md` | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | 43f331e0606661c0431f5b25cdc634a209896ff38f2c33daa1686ae823831810 |
| `kit/package/rhwp-LICENSE.txt` | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | fd3cc4ba437c92b30b2d8fab5a7bf864dd985841684f7bae51bba713e6139e73 |
| `release.log` | 23513d0ee3ae70a7a058420b0f1eb67adcdaef8c3b47d7c717138a6087fca1c1 |
| `zip.log` | 3451ec28ca9f965a04d03d3d20572d7d3d47b26f47df7c942303cf0f4e74495c |
| `wait.log` | f298419969695e4dd164276835e9bdf55753143c703942c73d67d37e03011c22 |
| `sample.pdf` | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `Jueony-0.1.0-win-x64-portable-1d38a1a85.zip` | c167d075dd9807bb904767f2854b10c0e0651ab3a8675982ab4af3e75fec7381 |
| `build.ps1` | 6af0ba0063684f2cbf8d3bce0629313adcb765baa178458b4df68df33665ed90 |
| `check-and-zip.ps1` | 8a5fc6962c3745dae15e8915f8ded1935dfe2cfd44bd50a1144a7236199f9f6e |
