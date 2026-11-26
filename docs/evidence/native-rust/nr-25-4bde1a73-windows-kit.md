# NR-25 Windows 휴대용 검수 키트 4bde1a73

2026-11-27 KST. 제품 기준 4bde1a73077857d6b1cbd5c802e2eba786611eba. 전용 작업트리 C:/Users/jjome/.codex/worktrees/c923/jueony, 브랜치 codex/jueony-parallel-16-packaging. 제품 입력은 고정 기준과 일치한다. 검수 스크립트에는 기존 Test-NativeWorkspaceExport.ps1 stdout 단언 76aab8cd30d3b66a952de8fc4f3b422f942ff2ef를 유지했다.

- 프로젝트의 공식 준비본을 전용 작업트리에 복사하고 기존 256패치 준비본은 별도 경로에 보관했다. `Test-NativePreparedEngine.ps1 -PreparedEngine <전용 257 사본> -ReferenceEngine <공식 준비본> -Cargo <Rust 1.93.1 cargo.exe>`로 2,117개 파일과 257개 패치 지문, upstream 1a76570e833917d15817415a53c09ad61ab3203f, source ID ccf528d99a449241 및 오프라인 의존성 경계를 대조했다.
- 00:05:28에 경쟁 Cargo·rustc·링커 부재와 2,766,704,640바이트 가용을 확인했다. 프로젝트 .tools/cargo 캐시와 새 target으로 `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-4bde1a73/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace`를 실행했다. 종료 0, 27분 25초. 256패치 RLIB는 가져오지 않았다.
- 표준 패키지와 동봉 설치기의 폐기 게시본 16개, ZIP 내부 파일 19개를 각각 원본과 SHA-256 대조했다. 스테이징 잔류 없음과 게시본 검증기 통과를 확인했다. Poppler 미동봉이다.
- TEMP·TMP·APPDATA·LOCALAPPDATA는 프로세스 전용 폐기 경로였다. 게시본 CLI는 HWP·HWPX 각 1쪽, HWP→PDF는 로컬 pdfinfo에서 A4 595.28 × 841.86pt 1쪽으로 확인했다. D2Coding 부재 경고가 있었고 시각 검수는 하지 않았다. 합성 업무 2개의 가져오기, 승인 stdout, 메시지·역할 귀속, 분리 프로필과 원본 보존이 통과했다.
- 이전 f514be8b ZIP·매니페스트·영수증, 합성 원본 두 개, 잠금 및 전용·공식 준비 매니페스트의 전후 지문이 일치했다. 실제 설치·GUI 실행·레지스트리·외부 요청·서명·푸시는 미실행이다.

저장소 루트에서 build/nr25/release-4bde1a73의 build.ps1과 check-and-zip.ps1을 새 출력으로 복사한 후 순서대로 실행한다. 같은 경로에 로그와 prepared-engine.json이 있다.

로컬 main 작업공간의 `build/nr25/release-4bde1a73`에는 검수 ZIP, `package.json`, `native-build.json`을 복사했다. 세 파일의 복사 전후 SHA-256과 ZIP 19개 항목을 다시 대조했다. 빌드 스크립트와 원시 로그는 위 전용 작업트리에 있다.

| 산출물 | 바이트 | SHA-256 |
| --- | ---: | --- |
| `kit/Install-NativeEditorPortable.ps1` | 5558 | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 5084 | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 14845 | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 80519 | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | 57745 | d6dac3baa7e2b64ce44cfecb2e7d0c1f2a60c1c8bc2bb89e804ea3a44d2b9293 |
| `kit/package/jueony-doc.exe` | 64541696 | c6bf9f3d18ceb5f2b382ea3ee6d5c87869fff5e482671fe5dabbc55bdcdac374 |
| `kit/package/jueony-editor-native.exe` | 70328832 | 9ce521b25f2aaa2bd7aa0f1a882616ca2d6fabb87aa8c876c55d612bc7c28532 |
| `kit/package/jueony-workspace.exe` | 64167936 | cf6c51ffb3cdf7eff3c2cb69ce8b37eab57fb966a2acd324687e7198080682f8 |
| `kit/package/LICENSE.txt` | 8289 | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | 484 | edf2d0e0c071338827665e0310153c6eb4470cff4e5ae184a7a8268950458c8a |
| `kit/package/NATIVE-GIX-NOTICES.md` | 14959 | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | 2926 | 36f66a3662a552badf00e3c0af9b95ae4fe4e9b41c86db3b66757ac506519177 |
| `kit/package/rhwp-LICENSE.txt` | 1093 | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | 13411 | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | 425661 | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 9899 | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 1055 | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | 79985 | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 4594 | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | 484 | edf2d0e0c071338827665e0310153c6eb4470cff4e5ae184a7a8268950458c8a |
| `prepared-engine.json` | 90 | f48408b47b60e1c33e4c3267f09a7deacbe6e1b0bc6d5b7181368e33544bc3e6 |
| `release.log` | 28085 | c3d4a89ae8bda8d427ce99e8a8c3d69f8b38ddffe606336677cdbabd5caafa43 |
| `zip.log` | 2290 | b3e393d25e4d0873cc18ee6a9463b91546a483a8b4f1b005582342657b19690b |
| `wait.log` | 434 | 78e15f2853958184d2409f531e39c9b82f303b3a012de33227ce8f4ab583497c |
| `input-hashes.log` | 1333 | 6a014d22a9359d535fe4464e94649178f9890753afe1e41b1c360d638323268f |
| `sample.pdf` | 12165 | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `Jueony-0.1.0-win-x64-portable-4bde1a73.zip` | 77089299 | 8b8425a13b99a3f082af0bfa51f37718670179009c8bdfb5b9bb8a926e26e6a7 |
| `build.ps1` | 4197 | ba6ba9e319bad4527727f73a7ce422da471d110303b49fd2feaf80834784b571 |
| `check-and-zip.ps1` | 1135 | dc2e756b08253383195a6da578755445f8cf8c3d076a191c49e1c53ac6338783 |
