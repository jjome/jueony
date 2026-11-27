# NR-25 Windows 휴대용 검수 키트 e6d65697

제품 기준 e6d65697b3df4047edf9c368bb1bca2e08ed49ce. 작업트리 C:/Users/jjome/.codex/worktrees/c923/jueony, ref refs/heads/codex/jueony-parallel-16-packaging. 제품·포장 입력은 고정 소스와 일치한다. 업무 smoke에 한해 기존 브랜치의 추가 검사를 실행했다.

공식 257패치 엔진 ccf528d99a449241, upstream 1a76570e833917d15817415a53c09ad61ab3203f. Windows GNU Rust 1.93.1과 기존 257 release target을 재사용했다.

- 고정 릴리스 시작 2026-11-27 10:00:53 KST. Cargo 경과 4m 47s. 릴리스·포장·별도 단언 종료 0.
- 표준 휴대용 설치기의 폐기 게시본 16개를 payload와 전량 SHA-256 대조했다. 스테이징 잔류 없이 매니페스트 검증을 통과했다. ZIP 내 19개 파일을 키트와 스트림 SHA-256으로 대조했다. Poppler 미동봉.
- ZIP file entries: 19; uncompressed bytes: 201194587.
- 합성 HWP·HWPX 각 1쪽, HWP PDF A4 1쪽(595.28 × 841.86pt), 업무 두 개 가져오기 후 독립 프로필·정확 stdout·업무별 메시지/역할·원본 보존을 확인했다. PDF 출력은 D2Coding 미설치 경고를 출력했으며, 확인 범위는 파일 구조와 용지 크기다. 실제 GUI, 운영 설치·프로필·파일 연결, 외부 서비스는 사용하지 않았다.
- 이전 a43/e2 키트, 정책/PDF 증거 및 합성 입력 70개 크기와 SHA-256이 전후 일치했다. 보존 목록은 build/nr25/prep-e6d65697/preserved-inputs.json이며 SHA-256은 114e2b5d59d9a698fecd47abcc49e22f6eea098f2cdf59a70917c20ca241c8c3이다.

재현 시 저장소 루트를 작업 디렉터리로 두고 build/nr25/release-e6d65697 아래의 build.ps1, check-and-zip.ps1, assert-smoke.ps1을 순서대로 사용한다. 기존 산출물을 보존하려면 스크립트를 새 전용 출력에 복사하고 TEMP·TMP·APPDATA·LOCALAPPDATA를 별도 폐기 경로로 지정한다. Cargo 호출은 아래와 같다.

~~~powershell
cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-4bde1a73/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace
~~~

| 파일 | 바이트 | SHA-256 |
| --- | ---: | --- |
| kit/Install-NativeEditorPortable.ps1 | 5558 | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| kit/New-NativeEditorAssociation.ps1 | 5084 | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| kit/Package-NativeEditor.ps1 | 14845 | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| kit/package/Cargo.lock | 80519 | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| kit/package/engine-source.json | 57745 | d6dac3baa7e2b64ce44cfecb2e7d0c1f2a60c1c8bc2bb89e804ea3a44d2b9293 |
| kit/package/jueony-doc.exe | 64910336 | 8ac03b0f6f51081929b8d8ce11e62435e3893283dedd638c67e2152b656bdda6 |
| kit/package/jueony-editor-native.exe | 71021056 | 4344df84a90d08326bd8f55fcd58f09a2ac4e6f952381be884711e34665b3303 |
| kit/package/jueony-workspace.exe | 64537088 | ce9b27694d384be62f8b8f25a2b93edf4df50706374b67b4fdd0bb9d7fb66e21 |
| kit/package/LICENSE.txt | 8289 | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| kit/package/native-build.json | 484 | 3043459f6722e138ce9066cfea45a9fa1fc08249aad525a7a51fbe3bc93c3ddf |
| kit/package/NATIVE-GIX-NOTICES.md | 14959 | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| kit/package/package.json | 2926 | eac51a66b9311d6db8851804881cfebea7784ad2a93602e1f8e72141019479e7 |
| kit/package/rhwp-LICENSE.txt | 1093 | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| kit/package/rhwp-THIRD_PARTY_LICENSES.md | 13411 | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| kit/package/Rust-COPYRIGHT-library.html | 425661 | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| kit/package/svg2pdf-LICENSE-APACHE.txt | 9899 | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| kit/package/svg2pdf-LICENSE-MIT.txt | 1055 | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| kit/package/svg2pdf-NOTICE.txt | 79985 | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| kit/package/THIRD_PARTY_NOTICES.md | 4594 | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| receipt.json | 484 | 3043459f6722e138ce9066cfea45a9fa1fc08249aad525a7a51fbe3bc93c3ddf |
| release.log | 18585 | 166f5ae29e78d7643ae9a194b762c1bd7ed32d1e4b70e0b3187acbf0bd081dc6 |
| zip.log | 2290 | 8a8fef64ab0a98d2c2b12e8928036feb4dfd1fda89281a6dc9a674ba5e33df48 |
| preserved.log | 54 | d2f9b64adf7b8a48ba0da6647019d525fa56e43a4ea8fc13a71746dfcb6490a8 |
| wait.log | 46 | a1738beaa2ca0bfc255fb5dd72c6b6317a563c422dfecbfe92fd820b21fe9de4 |
| sample.pdf | 12165 | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| Jueony-0.1.0-win-x64-portable-e6d65697.zip | 77588669 | 277e29eb4531b781f6bc075ff54a1690f5f4e6ec9618302f7cab71ac65ef04ea |
| build.ps1 | 4253 | 369481a8fa900c9d4beffb7d5f7da8f61352a760b524c9bc082f7d13e6fbd199 |
| check-and-zip.ps1 | 1139 | f4923b3c8d33b90b169fc87aa231dc235fca15a49ddbd8ae3e90bc34e76e0f97 |
| assert-smoke.ps1 | 1334 | fcc80f1444a14de7fcac04ea99b1ccf8fb05b7b19b3b7a8a172415f5494f4502 |
| assert-smoke.log | 137 | b4d0e07a020fdcda01f45b96bbf55c329d6f114c2039ec4194ae37376feafe7e |
