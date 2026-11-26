# NR-25 Windows 휴대용 검수 키트 5da2d0b6

제품 기준 5da2d0b62ffcf02769617997c502ba875b3105cf. 전용 worktree C:/Users/jjome/.codex/worktrees/c923/jueony, codex/jueony-parallel-16-packaging. 제품 소스, 엔진, 표준 패키저를 고정 기준과 대조했다. 기존 stdout 단언은 업무 CLI 검수에만 사용했다.

- 2026-11-27 06:36:39 KST에 경쟁 Cargo·Rust·링커 부재와 가용 4,041,445,376바이트를 확인했다. 기존 257패치 엔진 ccf528d99a449241, 동일 잠금, Windows GNU Rust 1.93.1 및 전용 기존 target을 재사용했다.
- `cargo metadata --format-version 1 --no-deps --locked --offline --manifest-path apps/editor-native/Cargo.toml` 및 `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-4bde1a73/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace` 통과. 릴리스 5분 49초, 전체 검수 종료 0.
- 표준 패키저로 새 키트를 구성해 폐기 게시 파일 16개와 ZIP의 19개 파일을 각각 SHA-256 대조했다. Poppler 미동봉이다. 폐기 TEMP·TMP·APPDATA·LOCALAPPDATA에서 합성 HWP·HWPX 각 1쪽 판독, HWP→A4 1쪽 PDF, 분리 업무 2개·메시지·역할·승인 stdout을 확인했다.
- `Verify-NativeWorkspaceCorpus.ps1 -DocumentCli <폐기 게시본 CLI> -DocumentCliSha256 <패키지 CLI SHA> -OutputDirectory <새 경로>` 통과. 합성 결재 제출본과 참조 입력을 검증했다. 명명 이력 이동, 재연결 등 GUI 동작은 미실행이다.
- 기존 a4e15142 키트, b215225a 준비본 등 36개의 크기와 SHA가 전후 일치했다. 합성 HWP SHA-256 01fa85048a4095d8e62c82d70085a5d1e986186c06fa115199b156fdf73e79ee, HWPX ed745c53062ea830f0c2468f0c1689638b671be0015314ee968d446cf3beec32, 업무 원본 a8c9de70f3106e27da226af5ae7d9579d40707b288a5c0c6e00013c69f0f8d65도 보존했다.
- 별도 [42차 앱·래퍼 근거](nr-26-batch42-windows-plan.md)는 ea2f74bfa에 보관됐다. 그 실행의 e6c0b6beddcec17340fa9173bff176ff896474e4와 이번 기준의 apps/engine/scripts 차이는 테스트 전용 model_runtime/tests.rs의 N037 시험 77줄뿐임을 Git으로 확인했다. 그 실측을 이번 정규 ZIP의 새 GUI 실행으로 집계하지 않는다. 실제 설치·실계정·레지스트리·외부 호출은 수행하지 않았다.

저장소 루트에서 build/nr25/release-5da2d0b6의 build.ps1과 check-and-zip.ps1을 새 출력에서 순서대로 실행한 뒤 코퍼스 검수기를 폐기 게시 CLI에 실행한다. 동일 경로에 해시 및 로그가 있다.

| 파일 | 바이트 | SHA-256 |
| --- | ---: | --- |
| `kit/Install-NativeEditorPortable.ps1` | 5558 | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 5084 | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 14845 | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 80519 | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | 57745 | d6dac3baa7e2b64ce44cfecb2e7d0c1f2a60c1c8bc2bb89e804ea3a44d2b9293 |
| `kit/package/jueony-doc.exe` | 64724480 | f5c264c1ac8fa141ee86a415bf25bf9ddd83d472b4fdfe64d7f5a3cb989ade24 |
| `kit/package/jueony-editor-native.exe` | 70771712 | 1eaa23b69efceee50ad016f0af9bd2c051fba5ec1919d5c4f934bd0bdfa19faa |
| `kit/package/jueony-workspace.exe` | 64350720 | 45701eb8f48cdb28e1facf5e41e085060515d7d3cc59cb51d711abd8e3033cce |
| `kit/package/LICENSE.txt` | 8289 | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | 484 | d85dece59da3125f76d4e9f695b83c92307a1d6acc9641fb2f973171e763da12 |
| `kit/package/NATIVE-GIX-NOTICES.md` | 14959 | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | 2926 | 792ca9876e159d011e2ce69e071cc8a5f7f49e69cbea3886f2754f28c7c6eb79 |
| `kit/package/rhwp-LICENSE.txt` | 1093 | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | 13411 | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | 425661 | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 9899 | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 1055 | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | 79985 | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 4594 | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | 484 | d85dece59da3125f76d4e9f695b83c92307a1d6acc9641fb2f973171e763da12 |
| `release.log` | 18585 | 295fd9a507c508029de70a1625ade7cd4abe8876be3cf73c5cff5be19945d99d |
| `zip.log` | 2290 | 87c8d874066569b1b234596885032dce44b9765ec3952e404bdcef4dc4a6b0e5 |
| `corpus.log` | 3299 | 08fe433bd4ffed3cbe2d05dfce1eb916af62c7db1009f4e024a3c472a132a47b |
| `preserved.log` | 387 | 379577196512cab35c028ee916d26309ad8b989205c83fc36157399ec43061b5 |
| `wait.log` | 62 | 5cc6c99ac6fcb0c1127a10fa7db1ffbed4cc2765dd3e90aa1919a9262876418f |
| `sample.pdf` | 12165 | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `approval-reference-corpus/corpus.json` | 3299 | 08fe433bd4ffed3cbe2d05dfce1eb916af62c7db1009f4e024a3c472a132a47b |
| `Jueony-0.1.0-win-x64-portable-5da2d0b6.zip` | 77405122 | c7da330ed6c03d889e0f2e4cc39108d72cdfda797bbb4aacf9dfb8e5e4c68d6f |
| `build.ps1` | 4253 | 588c963c0db9f4095a6702141378117d23861c8dc19029c6fd7e9961dcbf51c0 |
| `check-and-zip.ps1` | 1139 | 1866eaeb6282fc85d296b14d87db99f10b912c199a42919d9135365becf7b356 |
