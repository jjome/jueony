# NR-25 Windows 휴대용 검수 키트 8b7a9784

2026-11-26 KST. 제품 기준 8b7a978437b394edfd3fea2e1586a517da030b65. 전용 작업트리 C:/Users/jjome/.codex/worktrees/c923/jueony의 codex/jueony-parallel-16-packaging에서 apps, engine, scripts, NATIVE-GIX-NOTICES.md를 기준과 대조했다. 준비 엔진 2d33cc40da36477e, 256패치 및 Windows GNU Rust 1.93.1의 기존 전용 오프라인 캐시를 재사용했다.

- 14:01:18에 가용 메모리 4,794,744,832바이트와 경쟁 프로세스 부재를 확인했다. cargo metadata --no-deps --locked --offline이 통과했다. `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-888b4e2b/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace`는 종료 0, 5분 50초였다.
- 표준 패키저 및 휴대용 설치기로 만든 폐기 게시본 16개와 ZIP 내부 19개 파일을 각각 원본과 SHA-256 대조했다. 게시 스테이징은 남지 않았고 게시본 검증기가 통과했다. Poppler는 동봉하지 않았다.
- 게시본 CLI로 합성 HWP·HWPX 각 한 쪽을 읽었다. HWP에서 내보낸 PDF는 로컬 Poppler pdfinfo에서 A4 한 쪽이었다. D2Coding 부재 경고가 있었으며 PDF 시각은 검수하지 않았다.
- `scripts/Test-NativeWorkspaceExport.ps1 -Executable <폐기 게시본 jueony-workspace.exe>`로 합성 업무 2개, 업무별 메시지·역할 귀속과 원본·분리 프로필 보존을 확인했다. 결과는 build/rhwp-wrap/nr18-synthetic-export-00c3efa9766542daad63fd2edbd7acfb에 있다.

저장소 루트에서 새 출력의 build.ps1과 check-and-zip.ps1을 순서대로 실행한다. 스크립트와 로그는 build/nr25/release-8b7a9784에 있다. 이전 035377f54 ZIP의 SHA-256 950f45318105d47774aa41d0ae566b7e29cc2654af5a0f9e52fad8f5286709e7을 재확인했다. R08·R10·G110의 개별 GUI/Agent 실행은 이번 스모크 범위에 포함하지 않았다. 실제 설치, OS 연결, 사용자 프로필, 외부 요청, 서명, 업로드는 미실행이다.

| 산출물 | SHA-256 |
| --- | --- |
| `kit/Install-NativeEditorPortable.ps1` | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539 |
| `kit/package/jueony-doc.exe` | dd3d4f4741d3ec1cb1097f3ffb9a3810bb0d30638651e702dd9312e9ed70fe2b |
| `kit/package/jueony-editor-native.exe` | 4ee6809f0e90f3d5645d13e24855ba31f81e80c2e3d74bd1d4b129b1c540f90d |
| `kit/package/jueony-workspace.exe` | bcd0f4af0495c6d3880c88eeac301cf8dfe890de5f5325b84cfe15db73ee7f92 |
| `kit/package/LICENSE.txt` | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | c8e24676b0a17347030b75e7ee32a63919c2c6f8d5fec03c84a151bde72a1280 |
| `kit/package/NATIVE-GIX-NOTICES.md` | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | 16a2d5123e978f696d6ae81d4310dcec6eeb4a60df18aa3a7d4aa28e82b7cbc4 |
| `kit/package/rhwp-LICENSE.txt` | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | c8e24676b0a17347030b75e7ee32a63919c2c6f8d5fec03c84a151bde72a1280 |
| `release.log` | c36c173909a54a16b0e198bfac815791787c5bf13e1ad12414f913b66e7d1455 |
| `zip.log` | b9fccb2d5c3e1accbf6ac06d40ac71d76c2181e632a43a7c79d5b34329685786 |
| `wait.log` | 32e0bb508d89faf29bd305518aafe8ed011020d749373eb0209249a152c04509 |
| `sample.pdf` | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `Jueony-0.1.0-win-x64-portable-8b7a9784.zip` | 2cc1fb7807b3b96e5879dc7bbb8efa6394003662e035750ab0bfaaad0197411f |
| `build.ps1` | a012d7f83a6c8debde6b04edafae36b85138249e619f5bc205a65212b0481530 |
| `check-and-zip.ps1` | 6027e7ccc75fc63c3c548e0f054ef3d53ed82d3a55a1c6abdfb59ee55f0c19c3 |
