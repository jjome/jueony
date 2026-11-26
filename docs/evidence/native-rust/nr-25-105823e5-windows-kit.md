# NR-25 Windows 휴대용 검수 키트 105823e5

제품 기준 105823e515ba9538372abc3e514f58ec61d0dc50. 전용 worktree C:/Users/jjome/.codex/worktrees/c923/jueony에서 apps, engine, 표준 패키저를 고정 기준과 대조했다. 이전 7942101f 근거 문서는 병합에서 전용 원본을 보존했다. 업무 검수에만 기존 stdout 단언 스크립트를 사용했다.

- 2026-11-27 03:20:00 KST, 경쟁 Cargo·Rust·링커 부재와 가용 4,322,820,096바이트를 확인했다. Windows GNU Rust 1.93.1, 공식 257패치 ccf528d99a449241, 동일 Cargo.lock과 기존 257 릴리스 target을 재사용했다.
- `cargo metadata --format-version 1 --no-deps --locked --offline --manifest-path apps/editor-native/Cargo.toml` 및 `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-4bde1a73/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace` 통과. 릴리스 5분 25초.
- 표준 패키저의 폐기 게시 16개와 ZIP의 19개 파일을 각각 SHA-256 대조했다. Poppler 미동봉이다. 합성 HWP·HWPX 각 1쪽, A4 PDF 1쪽, 합성 업무 2개 가져오기, 승인 stdout, 메시지·역할 귀속과 별도 프로필 보존이 통과했다. 검수 전후 기존 7942101f 등을 포함한 80개 파일의 크기와 SHA는 동일했다.
- `Verify-NativeWorkspaceCorpus.ps1 -DocumentCli <폐기 게시본 jueony-doc.exe> -DocumentCliSha256 <패키지 CLI SHA> -OutputDirectory <새 폐기 코퍼스>` 통과. 양형식 결재 제출본·현재 문서의 구조와 장비비 값, 참조 입력 파일을 확인했다. 코퍼스 자체의 namedVersionAndCellNavigation, reconnect, workspaceIsolation, lateProtection, release는 NOT_RUN이다.
- 제품의 Git 이력에서 R04 두 줄 검토의 문서 어댑터 진입 394e596b0, R11 원자 게시 f2402aa47, 업무 내 이름 변경 165e4b5cb를 확인했다. 위 CLI 검수에서 이 세 기능의 GUI 진입을 실행하지는 않았다. 실제 설치, GUI, 레지스트리, 실제 사용자 프로필, 외부 요청·서명·업로드는 미실행이다.

저장소 루트에서 build/nr25/release-105823e5의 build.ps1과 check-and-zip.ps1을 새 출력 폴더에서 순서대로 실행한다. 폐기 TEMP·TMP·APPDATA·LOCALAPPDATA를 프로세스에만 지정한다. 같은 디렉터리에 영수증, 코퍼스 및 원시 로그가 있다.

| 파일 | 바이트 | SHA-256 |
| --- | ---: | --- |
| `kit/Install-NativeEditorPortable.ps1` | 5558 | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 5084 | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 14845 | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 80519 | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | 57745 | d6dac3baa7e2b64ce44cfecb2e7d0c1f2a60c1c8bc2bb89e804ea3a44d2b9293 |
| `kit/package/jueony-doc.exe` | 64664576 | 5e4cb743b4de0538159bd3f5e3448ab88baf8d41ccaa574d8d9ce1fcc7d5947d |
| `kit/package/jueony-editor-native.exe` | 70646272 | 7ad70157a42e8e0451510d87b3a26c1d03012987f91f357226e6268bd3d01bd6 |
| `kit/package/jueony-workspace.exe` | 64290304 | 15191a5f02664c03b18cdacf991abe3ed9e0139549651e2c3b93c552a97b6cac |
| `kit/package/LICENSE.txt` | 8289 | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | 484 | 82de5f06d336d8df1e50b86df4fd426fa6321cd1dbf3b6a3786913ee9034965d |
| `kit/package/NATIVE-GIX-NOTICES.md` | 14959 | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | 2926 | 6323df8bef50f5f80edcb56b13fd60990d798acc2f67eff8b0437ba8ed8e115c |
| `kit/package/rhwp-LICENSE.txt` | 1093 | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | 13411 | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | 425661 | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 9899 | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 1055 | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | 79985 | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 4594 | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | 484 | 82de5f06d336d8df1e50b86df4fd426fa6321cd1dbf3b6a3786913ee9034965d |
| `release.log` | 18585 | 32c62eee17d338fe50678b9b2c2939559f103dc1528635ef149d8bb8053ef34d |
| `zip.log` | 2290 | ab6c2c3d21e09a9110562f18c1b158079c49a08434e6c6fa63deed8f2b0c58b8 |
| `corpus.log` | 3299 | f550a1a2a607f76be84a8dc21782e19dba76724ce5adcb44613884d2a8f05dca |
| `preserved.log` | 54 | 2f49dddea556e53961eac96316b0256eb4d7f285d807fe7e32915fd4d3cbf9cd |
| `wait.log` | 124 | d8f7216b75bddd898b3153917b23b59627dc59a3cf356bc5c7e8801361ce6a17 |
| `sample.pdf` | 12165 | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `approval-reference-corpus/corpus.json` | 3299 | f550a1a2a607f76be84a8dc21782e19dba76724ce5adcb44613884d2a8f05dca |
| `Jueony-0.1.0-win-x64-portable-105823e5.zip` | 77267975 | d77abd9048d39efe46e035adc57545f73f49930890ca939c0d30d6a671eb871d |
| `build.ps1` | 4253 | 157663ad7c87d2b8764d0197134e245627f51404a1cf41c7e5413d4d19ea0af9 |
| `check-and-zip.ps1` | 1139 | 0f3db0302e2a9c8bfcf7cc13a961c357e15b68d2b23ec95e2a30133e44309bf7 |
