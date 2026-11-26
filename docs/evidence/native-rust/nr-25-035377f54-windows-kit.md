# NR-25 Windows 휴대용 검수 키트 035377f54

2026-11-26 KST. 전용 작업트리 C:/Users/jjome/.codex/worktrees/c923/jueony, codex/jueony-parallel-16-packaging. 제품 기준 035377f54c8a857992cfcb07060d5c0ed75fd1b6. apps, engine, scripts, NATIVE-GIX-NOTICES.md는 기준과 일치했다. 준비 rhwp upstream 1a76570e833917d15817415a53c09ad61ab3203f, source ID 2d33cc40da36477e, 256패치다.

- Rust 1.93.1 Windows GNU와 기존 전용 오프라인 캐시를 사용했다. cargo metadata --no-deps --locked --offline 통과. 13:29:11에 가용 물리 메모리 4,839,362,560바이트와 경쟁 Cargo·rustc·ld·lld 부재를 확인했다.
- `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-888b4e2b/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace` 종료 0, 4분 29초.
- 패키저 및 동봉 설치기의 새 폐기 게시본 16개 파일 이름과 SHA-256이 일치했다. 스테이징 잔류 없음과 게시본 검증기 통과를 확인했다. ZIP 내부 19개 파일도 키트와 전량 SHA-256이 일치했다. Poppler 미동봉이다.
- 게시본 CLI의 합성 HWP·HWPX 판독은 각 1쪽. HWP에서 내보낸 샘플은 로컬 pdfinfo에서 A4 595.28 × 841.86pt 한 쪽이었다. D2Coding 부재 경고와 이전 겹침 표본과 동일한 PDF SHA를 기록했다. 시각 검수는 반복하지 않았다.
- 게시본 CLI로 scripts/Test-NativeWorkspaceExport.ps1이 통과했다. 합성 업무 2개, 업무별 메시지와 역할, 원본 바이트와 분리 프로필 보존을 확인했다. 임시 업무 결과는 build/rhwp-wrap/nr18-synthetic-export-8cd49680e3954f8b91424332331fed7a에 있다.

저장소 루트에서 새 출력 경로의 build.ps1과 check-and-zip.ps1을 차례대로 실행한다. 스크립트와 로그는 build/nr25/release-035377f54에 있다. 기존 1d38a1a85 ZIP 지문 c167d075dd9807bb904767f2854b10c0e0651ab3a8675982ab4af3e75fec7381을 다시 확인했다. 실제 설치·GUI·사용자 프로필·외부 배포 및 이번 기준의 신규 UI 기능별 검수는 미실행이다.

| 산출물 | SHA-256 |
| --- | --- |
| `kit/Install-NativeEditorPortable.ps1` | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539 |
| `kit/package/jueony-doc.exe` | 40a35c0a262ac809dbde2dc7a98c18fc26397dda0560cd8b573377201cd5ca10 |
| `kit/package/jueony-editor-native.exe` | 4b6b7e54319b72c213212a04e262b8ed3b163800de655dc15318906b910383c0 |
| `kit/package/jueony-workspace.exe` | 823704e0aef6b9277b9f6f74ca16ebe00d31293f0b8838f0ac9886ca7722c1be |
| `kit/package/LICENSE.txt` | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | ed052fa94959ce8203ecdfed5027e0079bdbde159831469874dccafe6e3efd81 |
| `kit/package/NATIVE-GIX-NOTICES.md` | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | 20cee5ce3b2223ec508d257cdfba971e5e6381df94b5f5bfc569be8be553106b |
| `kit/package/rhwp-LICENSE.txt` | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | ed052fa94959ce8203ecdfed5027e0079bdbde159831469874dccafe6e3efd81 |
| `release.log` | ced9c693a85b2868709dc080d8f62fcec87ee7f654cda9075e0a7b688d67f02c |
| `zip.log` | 34b2748b3815e938504e3c64b6f3d90936a3b087adc000bc1516b6bfab717007 |
| `wait.log` | 477439e87300c854b1fa39a927619f555128124de29bef5b613d57cc523f402a |
| `sample.pdf` | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `Jueony-0.1.0-win-x64-portable-035377f54.zip` | 950f45318105d47774aa41d0ae566b7e29cc2654af5a0f9e52fad8f5286709e7 |
| `build.ps1` | 59309076991774b0b0d855b7b439273d18f245b2985ed11b22c32546168330a4 |
| `check-and-zip.ps1` | 135c81db4d0456c070e8a950a5fbeb5e716f1f0ecf450a172b7533018713753e |
