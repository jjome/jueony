# NR-25 Windows 휴대용 검수 키트 f514be8b

2026-11-26 KST. 제품 기준 f514be8b99f6260a065b8e9a841612ccb47ae928. 전용 작업트리 C:/Users/jjome/.codex/worktrees/c923/jueony의 codex/jueony-parallel-16-packaging에서 제품 입력 apps, engine, scripts 및 NATIVE-GIX-NOTICES.md를 대조했다. 유일한 예외는 검수에만 쓴 기존 Test-NativeWorkspaceExport.ps1 stdout 단언 76aab8cd30d3b66a952de8fc4f3b422f942ff2ef다.

- Windows GNU Rust 1.93.1, 기존 오프라인 캐시, 준비 엔진 2d33cc40da36477e의 256패치와 동일 Cargo.lock을 사용했다. 22:30:40에 가용 4,607,647,744바이트 및 경쟁 Cargo·rustc·링커 부재를 확인했다.
- `cargo metadata --format-version 1 --no-deps --locked --offline --manifest-path apps/editor-native/Cargo.toml`과 `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-888b4e2b/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace` 통과. 릴리스 4분 30초.
- 표준 패키저·키트 생성기와 동봉 설치기의 새 폐기 게시를 사용했다. 게시본 16개와 ZIP 내부 파일 19개를 각각 원본과 SHA 대조했다. 게시용 스테이징은 남지 않았고 게시본 검증기가 통과했다. Poppler 미동봉이다.
- 프로세스에만 TEMP·TMP·APPDATA·LOCALAPPDATA 폐기 경로를 지정했다. 게시본 CLI의 HWP·HWPX 합성 판독은 각 1쪽, PDF는 로컬 pdfinfo에서 595.28 × 841.86pt A4 1쪽이었다. D2Coding 부재 경고가 있었고 PDF 시각은 검사하지 않았다. 업무 가져오기에서 합성 업무 2개, 승인 stdout 범위, 메시지·역할 귀속, 원본·별도 프로필 보존을 확인했다. 업무 산출물은 build/rhwp-wrap/nr18-synthetic-export-1fb151f676c24b73b4f860c39d65951a다.
- 이전 ff812573 ZIP·매니페스트·영수증, 합성 두 원본 및 잠금·준비 엔진 매니페스트의 전후 SHA가 일치했다. 실제 설치·GUI 실행·레지스트리·서명·외부 업로드는 미실행이다.

저장소 루트에서 build/nr25/release-f514be8b의 build.ps1과 check-and-zip.ps1을 새 출력 경로로 복사하고 폐기 환경에서 순서대로 실행한다. 다음 지문과 원시 로그는 같은 경로에 있다.

| 산출물 | SHA-256 |
| --- | --- |
| `kit/Install-NativeEditorPortable.ps1` | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539 |
| `kit/package/jueony-doc.exe` | 7867455ff2d1517c00148d663fcc6660e3b4cd1d36964cd4571ff8e5c8e80fa7 |
| `kit/package/jueony-editor-native.exe` | a63d191c758ad70206761e084a27c02a1366079db06386779c5f03f2749ad77f |
| `kit/package/jueony-workspace.exe` | 0af87da4be429156938f73750611fa0375a97d12e26633ca00ddd3e2c3e3a8dd |
| `kit/package/LICENSE.txt` | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | b1b8b8c6a5f74b13019be216b8bd269e97a9b363ed4143ce2f96bbd438dbb5fe |
| `kit/package/NATIVE-GIX-NOTICES.md` | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | 36376defd66720042df6e6c6382c81e82933e847da8fc2fbada76a7d087cbb39 |
| `kit/package/rhwp-LICENSE.txt` | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | b1b8b8c6a5f74b13019be216b8bd269e97a9b363ed4143ce2f96bbd438dbb5fe |
| `release.log` | da47e6ec95fd760c44bb34a858bd6e3450f08342cdd331820e1b0177934ef9fe |
| `zip.log` | 14feb3218848072f50febd2d5b6e064b61abb4e5e884784b9c9bb77f685916b4 |
| `wait.log` | a4dd17113e5de9e13571b8336e6fd9ba8dc9a5c4d385ee87c3df837af90fdd9c |
| `input-hashes.log` | 5573a2b264e56cd49b2f95374507041779203e2bba12491be0d8f6d6a9013770 |
| `sample.pdf` | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `Jueony-0.1.0-win-x64-portable-f514be8b.zip` | fd2d085b869074d1df9dd225c3becd7a95400cbaba9cc297078e20db5a993283 |
| `build.ps1` | e0d325e32779b7b2f16a291da6b3533448dcc17311b74a8bcd965184a3dc0f48 |
| `check-and-zip.ps1` | 49472e4bf2c4762d43511cb988dffbb86676f7b60346bf91fff81eff06c70e31 |
