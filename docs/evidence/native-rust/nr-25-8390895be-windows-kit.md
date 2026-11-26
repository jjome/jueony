# NR-25 Windows 휴대용 키트 검수

2026-11-26 KST, 전용 worktree `C:/Users/jjome/.codex/worktrees/c923/jueony`의 `codex/jueony-parallel-16-packaging`에서 실행했다. 제품 기준은 `8390895be8a2cb1ae6f4980a1035227191140029`다. 빌드 전에 `git diff --quiet <기준> -- apps engine scripts NATIVE-GIX-NOTICES.md`로 제품 경로 일치를 확인했다.

## 재현 명령과 결과

- 준비 엔진의 upstream은 `1a76570e833917d15817415a53c09ad61ab3203f`, 패치는 256개, source ID는 `2d33cc40da36477e`다. 아래 `engine-source.json`과 `Cargo.lock` SHA-256은 준비본 및 빌드 입력과 일치했다.
- 가용 물리 메모리 5,094,969,344바이트와 경쟁 Cargo·Rust·링커 프로세스 부재를 확인한 뒤 시작했다. Rust 1.93.1과 기존 LLVM MinGW를 사용했다. 이전 릴리스 전용 Cargo 캐시와 증분 target을 재사용했고 키트, 영수증, 검수 출력은 새 경로에 생성했다.
- `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-888b4e2b/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace` 통과. 4분 51초, 컴파일 경고는 실행 로그에 남겼다.
- `Package-NativeEditor.ps1`에 고정 엔진, 릴리스 디렉터리, 영수증, Rust 저작권 및 두 CLI 옵션을 전달하고, `New-NativeEditorOfflineKit.ps1`에 산출 payload와 신뢰 매니페스트 SHA를 전달했다. 키트에는 Gitoxide를 포함한 기존 제3자 고지와 라이선스가 들어 있다.
- 동봉 `Install-NativeEditorPortable.ps1`에 키트 package와 신뢰 SHA 및 새 `scratch-install` 루트를 전달했다. 게시된 버전 폴더의 16개 파일 이름과 SHA-256이 소스 payload와 일치했고 스테이징 잔류가 없었다. `Package-NativeEditor.ps1 -VerifyDirectory`로 게시본을 다시 검증했다.
- 게시본 `jueony-doc inspect`로 `apps/editor-native/tests/fixtures/win32-input-field.{hwp,hwpx}`를 각각 열어 형식과 1쪽을 확인했다. 게시본 `jueony-doc export-pdf`의 합성 HWP 출력은 독립 Poppler `pdfinfo`에서 A4 595.28 × 841.86pt 1쪽이었다. D2Coding 폴백 글꼴 경고가 있었고, PDF는 알려진 이모지 겹침의 이전 표본과 SHA가 같았다. 시각 회귀는 이번에 재검사하지 않았다.
- `scripts/Test-NativeWorkspaceExport.ps1 -Executable <게시본 jueony-workspace.exe>` 통과. 명시한 폐기 경로에서 합성 업무 2개의 이관 요약을 별도 프로세스에서 읽고, 가져온 메시지와 역할이 업무별로 보존되며 원본 SHA와 분리된 프로필이 그대로임을 확인했다. 문서 Git 타임라인과 GUI 런타임은 미실행이다.
- 이전 `38f3b91a7` 키트는 별도 경로에 유지했고 기존 package.json SHA-256 `592debcf6edf1403e4bc5a1930457f36e2c3350ba0839eedef8aea9ed5286bb3`을 재확인했다. 실제 설치, 레지스트리, 파일 연결, 사용자 프로필·계정, 서명과 외부 배포는 미실행이다.

## 산출물

`build/nr25/release-8390895be`에 `kit/`, `receipt.json`, `kit.json`, `sample.pdf`, `build.ps1`, `input-hashes.log`, `wait.log`, `release.log`가 있다. 일회성 업무 검수 출력은 `build/rhwp-wrap/nr18-synthetic-export-9f280f8a90264f58905a41009cea1f80`에 있다.

신뢰 매니페스트 SHA-256은 `96daa7c4e7e561bb390d8d9e7a2e9c925d39610f0f12cfcad506b8de04e3828e`다.

| 파일 | SHA-256 |
| --- | --- |
| `kit/Install-NativeEditorPortable.ps1` | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539 |
| `kit/package/jueony-doc.exe` | c37d91b65ee08350a46cb8095a3dfa08cfff8b598aee1109ef35f44bfda86691 |
| `kit/package/jueony-editor-native.exe` | 621a49e86be07c3bdd2785f3ee2a875bc1a87eeb51ce15033c7536918271126c |
| `kit/package/jueony-workspace.exe` | 503c89bd5a50a450142bbbb6625899d6dc93a2b44585c6781b797d864e64a502 |
| `kit/package/LICENSE.txt` | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | e87cd7d9d6f5eecc1d8fbf0373a0c9b9e3a581a6dbf3e3a8e2c60e888a875e51 |
| `kit/package/NATIVE-GIX-NOTICES.md` | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | 96daa7c4e7e561bb390d8d9e7a2e9c925d39610f0f12cfcad506b8de04e3828e |
| `kit/package/rhwp-LICENSE.txt` | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | e87cd7d9d6f5eecc1d8fbf0373a0c9b9e3a581a6dbf3e3a8e2c60e888a875e51 |
| `kit.json` | 41b820511e7ef150ff91a4bc4e4ec13ae86e4e5d0e901865e4c43977508c48f8 |
| `sample.pdf` | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `input-hashes.log` | 38407ff74a465c0c51e52f121c8d5562ddca91ca96105b117cd76e03c468dac8 |
| `wait.log` | 07e5f8976b40a292315c1ae62335e7249d2fae4d3ffd740517593a6100c15afe |
| `release.log` | 54c898475c535bfeb258d26c784791e9b1a8c1c883abe35e8c818bdc194f8de4 |
| `build.ps1` | 69b3678dc33cc12c49c86ee83397106c238966932b34a39bddee3163ad172c0a |
