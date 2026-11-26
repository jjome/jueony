# NR-25 Windows 휴대용 검수 키트 ddb5a56d

제품 기준 ddb5a56d854960d176468829fe27c47400446c78. 전용 worktree C:/Users/jjome/.codex/worktrees/c923/jueony, codex/jueony-parallel-16-packaging. apps, engine 및 표준 패키징 스크립트는 기준과 일치했다. 기존 stdout 단언 스크립트는 업무 검수에만 사용했다.

- 2026-11-27 04:11:01 KST, 경쟁 Cargo·Rust·링커가 없고 가용 메모리 4,147,302,400바이트인 상태에서 시작했다. 기존 공식 257패치 준비 엔진 ccf528d99a449241과 동일 Windows GNU Rust 1.93.1/잠금 캐시를 재사용했다.
- `cargo metadata --format-version 1 --no-deps --locked --offline --manifest-path apps/editor-native/Cargo.toml`과 `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-4bde1a73/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace` 통과. 릴리스 5분 32초.
- 표준 패키저의 폐기 게시 파일 16개 및 ZIP 19개를 각각 키트와 SHA-256 대조했다. Poppler 미동봉이다. 폐기 TEMP·TMP·APPDATA·LOCALAPPDATA에서 합성 HWP·HWPX 각 1쪽 판독, A4 PDF 1쪽 내보내기, 업무 2개의 메시지·역할·분리 프로필 및 승인 stdout 범위를 확인했다. 기존 105823e5를 포함한 파일 107개의 크기와 SHA가 전후 일치했다.
- `Verify-NativeWorkspaceCorpus.ps1 -DocumentCli <폐기 게시본 CLI> -DocumentCliSha256 <패키지 CLI SHA> -OutputDirectory <새 경로>` 통과. 결재 제출본·현재 문서 양형식의 입력과 참조 자료 지문을 검증했다. 코퍼스의 GUI 이력 이동, 참조 재연결, 보호 전환은 미실행이다.
- 고정 소스 document_menu.rs의 메뉴 enum과 표시·ID 매핑이 1853을 ModelSimpleCellTextWithExcel로 등록하고 window.rs가 OpenAI 선택 셀 명령으로 전달한다. PNG 경계 코드는 76ff517b5에 포함된다. 별도 [34차 Windows 통합 근거](nr-26-batch34-windows-verification.md)는 main 55cbcbdc3에 기록됐으며, 그 소스는 5f7d057ea574912b06e592977c56856e6bf2621f다. 해당 실행의 Excel 3/3 및 PNG 표적 결과를 이 ZIP의 GUI 실행으로 집계하지 않는다. 이번 ZIP에서는 GUI와 실계정, 실제 Known Folder·설치·레지스트리·서명·외부 요청을 사용하지 않았다.

저장소 루트에서 build/nr25/release-ddb5a56d의 build.ps1과 check-and-zip.ps1을 새 출력 경로에서 순서대로 실행한 뒤 폐기 게시본 CLI를 코퍼스 검수기에 전달한다. 영수증, 코퍼스와 로그는 같은 경로에 있다.

| 파일 | 바이트 | SHA-256 |
| --- | ---: | --- |
| `kit/Install-NativeEditorPortable.ps1` | 5558 | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 5084 | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 14845 | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 80519 | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | 57745 | d6dac3baa7e2b64ce44cfecb2e7d0c1f2a60c1c8bc2bb89e804ea3a44d2b9293 |
| `kit/package/jueony-doc.exe` | 64644608 | 201b439a3d8e7ea7c8c488ec97dbee425f8d9f029f0960cd5e5dd5aa4092f692 |
| `kit/package/jueony-editor-native.exe` | 70657024 | 582eeb5a03af8853923ea3c92618c87f45c80b707726f7996fbcefd8320cbeb3 |
| `kit/package/jueony-workspace.exe` | 64269312 | 5afb8c3387d67245f44ea43cba6d41f0ae57ff22c6db2586f2762374dc86016e |
| `kit/package/LICENSE.txt` | 8289 | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | 484 | b6b37e724062de698376ed9d4aa415073bab59d81c7c6556780ab380eae19dce |
| `kit/package/NATIVE-GIX-NOTICES.md` | 14959 | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | 2926 | 2c65384ccdffa77d888700fca65e142e32c97cd7cbafb854580c07aed3e992b0 |
| `kit/package/rhwp-LICENSE.txt` | 1093 | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | 13411 | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | 425661 | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 9899 | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 1055 | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | 79985 | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 4594 | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | 484 | b6b37e724062de698376ed9d4aa415073bab59d81c7c6556780ab380eae19dce |
| `release.log` | 18585 | 05a636040a63da059eaf6e73aace41c777dd4cb7bd950c01692fdf37c5f77ee1 |
| `zip.log` | 2290 | b10070874f86669c48c656da1dbfc5bc27ef829a5205a2de82d3b07738007ea5 |
| `corpus.log` | 3299 | 8900d3bfd00e04dfc11df4a800336262c66926f4baf7f9b0d79d2595b45b4d9b |
| `preserved.log` | 56 | 0d326edd17ec23a8b6a27c26ab0114bdacdc63d0cd13480ed49e12ac66b7f97c |
| `wait.log` | 62 | d8149e7ae0359ec571608fd7526556f980cc738895f413c5fc1d86ba954928f3 |
| `sample.pdf` | 12165 | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `approval-reference-corpus/corpus.json` | 3299 | 8900d3bfd00e04dfc11df4a800336262c66926f4baf7f9b0d79d2595b45b4d9b |
| `Jueony-0.1.0-win-x64-portable-ddb5a56d.zip` | 77297495 | eb02fcbb29ab9e00e98a7bfe98932e5f73c384aef3fc347022b8de025ed82368 |
| `build.ps1` | 4253 | 2178ce9fe34cf2602c1717611f40c9fba7466fffa686dafd70c5f299ab1dc0c4 |
| `check-and-zip.ps1` | 1139 | 30f4db2b28fb275d159dfc9498e146af62b79d00469ddf8c2106f64989fcc43c |
