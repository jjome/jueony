# NR-25 Windows 휴대용 검수 키트 b52b40691

2026-11-26 KST. 전용 작업트리 C:/Users/jjome/.codex/worktrees/c923/jueony, 브랜치 codex/jueony-parallel-16-packaging. 제품 기준 b52b406910730a201696f0e929219dbcd369de65. 빌드 전후 apps, engine, scripts 및 NATIVE-GIX-NOTICES.md가 기준과 일치했다. 엔진 upstream은 1a76570e833917d15817415a53c09ad61ab3203f, source ID 2d33cc40da36477e와 256패치다.

- 11:49:39에 가용 물리 메모리 4,509,216,768바이트 및 경쟁 Cargo·rustc·링커 없음 확인 후 시작했다. Rust 1.93.1, 준비 엔진과 기존 release-888b4e2b 전용 증분 캐시를 재사용했다. `cargo metadata --format-version 1 --no-deps --locked --offline` 통과. `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-888b4e2b/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace`가 6분 17초에 종료 0으로 완료됐다.
- 패키저에 엔진·영수증·Rust 고지 및 두 CLI 옵션을 전달하고 새 출력으로 오프라인 키트를 생성했다. 신뢰 매니페스트를 지정해 동봉 설치기로 새 scratch-install에 게시한 16개 파일을 원본 payload와 전량 해시 대조했다. 스테이징 잔류가 없었고 게시본 패키지 검증기가 통과했다. ZIP 안의 파일 19개도 키트 디렉터리와 각각 SHA-256이 일치했다.
- 게시본 CLI에서 HWP/HWPX 합성 파일을 각각 1쪽으로 읽었다. HWP에서 내보낸 PDF는 로컬 Poppler에서 A4 1쪽이었다. D2Coding 부재 경고와 앞선 표본과 동일한 PDF 지문을 기록했다. 글리프 시각 검사는 수행하지 않았다.
- 게시본 업무 CLI로 합성 업무 2개, 메시지와 역할 보존, 분리 프로필과 원본 무변경을 확인했다.
- 게시본 G129 재실행에서 DOCX 검토·승인·HWPX 재열기의 2×2 표와 전후 문단을 확인했다. PDF 검토·승인·재열기는 한글·U+1F600 및 3쪽 순서, 표·셀 0개를 확인했다. 두 변환에서 오답 지문, 검토 뒤 같은 경로의 원본 변경, 기존 대상이 거절됐고 기존 바이트가 보존됐다. PDF는 고정 Poppler SHA-256 1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f을 사용했으며 누락 추출기도 거절했다.

저장소 루트에서 새 출력에 `build/nr25/release-b52b40691/build.ps1` 및 `check-and-zip.ps1` 순서로 실행한다. 두 변환 검수는 같은 디렉터리의 check-docx.py와 check-pdf.py, 입력은 기존 합성 G129 PDF와 이전 키트의 합성 sample.pdf다. 이전 8390895be 키트의 매니페스트 SHA-256 96daa7c4e7e561bb390d8d9e7a2e9c925d39610f0f12cfcad506b8de04e3828e를 재확인했다. 정규 GUI 실행, 사용자 프로필·자격증명, 레지스트리·파일 연결, 서명·배포는 미실행이다.

| 산출물 | SHA-256 |
| --- | --- |
| `kit/Install-NativeEditorPortable.ps1` | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539 |
| `kit/package/jueony-doc.exe` | 5b2b494d85f157f1be241345ccced15c2d1b026926e634b18d968b61094da79f |
| `kit/package/jueony-editor-native.exe` | e9340997976122ebc0dcbdd727de63ca7d9763b3e75f683b7b05d165171bf34b |
| `kit/package/jueony-workspace.exe` | 567328d5f9025d260e76aa9efc9d1c5f13aa169ec5fa27234ed44a03e87dd883 |
| `kit/package/LICENSE.txt` | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | f7e80d460cc504b160a4087fb285753ca0e6846b4b6e17ed730b6081f8037d3e |
| `kit/package/NATIVE-GIX-NOTICES.md` | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | 10456db96df272a4a13975b0f20677e53a5c60bb875c5720073e7cfc7a8696b4 |
| `kit/package/rhwp-LICENSE.txt` | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | f7e80d460cc504b160a4087fb285753ca0e6846b4b6e17ed730b6081f8037d3e |
| `release.log` | e7ef60ed20ef1a084b39cfeb55559cb1ee4ee60b92849699528268ca9fae4a5e |
| `zip-and-conversion.log` | f9cb4b3d41ce024e47b1511f9e2b5b5b4c935731828c48d6ef2a05ac9f9a45d0 |
| `wait.log` | 0f4e721c4af8bffd44c953861722f1809a328e137bd620e17efe7b4ea5f8a244 |
| `sample.pdf` | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `Jueony-0.1.0-win-x64-portable-b52b40691.zip` | 3e00c86e53a83b8973fdbc415a8b5cd88b96b0bbf5d067840c44897c5f83a925 |
| `build.ps1` | 2ae1bfe11754ceb6ef18aee476b7b14a5356225d2e7a548073be1ee83159f6c1 |
| `check-and-zip.ps1` | 1f82a646b400cb6f50fa15dc5de742b8d2c5c1f3d783777124b92ca22cd67fe3 |
| `check-docx.py` | 567b2dc99b1a55b943dbd45f4b776e92f72badc8b9e0e68e3921a3e843a44cff |
| `check-pdf.py` | c97b6b4c97105cf7ff3b253b1605c8d96ebbbfe0cb83d2903e3db2942631b587 |
