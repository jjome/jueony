# NR-25 Windows 휴대용 검수 키트 e2b459cd

제품 기준 e2b459cd68488a51a8bff8bb4913735adf2385f9. 전용 worktree C:/Users/jjome/.codex/worktrees/c923/jueony, codex/jueony-parallel-16-packaging. 제품 소스·엔진·표준 패키저를 기준과 대조했다. 기존 stdout 단언은 업무 검수에만 사용했다.

- 2026-11-27 07:51:52 KST, 경쟁 프로세스가 없고 가용 메모리 4,706,476,032바이트인 상태에서 착수했다. 공식 준비 엔진 ccf528d99a449241 257패치, 동일 Cargo.lock, Windows GNU Rust 1.93.1 및 기존 전용 target을 재사용했다.
- `cargo metadata --format-version 1 --no-deps --locked --offline --manifest-path apps/editor-native/Cargo.toml`과 `cargo build --release --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr25/release-4bde1a73/target --bin jueony-editor-native --bin jueony-doc --bin jueony-workspace` 통과. 릴리스 4분 39초, 종합 종료 0.
- 표준 패키저의 폐기 게시 16개와 ZIP 구성 19개를 각각 SHA-256 대조했다. Poppler 미동봉이다. 합성 HWP/HWPX 각 1쪽, A4 PDF 1쪽, 분리 업무 2개·메시지·역할 귀속 및 승인 stdout을 확인했다. `Verify-NativeWorkspaceCorpus.ps1`은 제품 문서 CLI의 고정 SHA로 결재 제출본과 참조 입력을 검수했다. 명명 이력 이동과 재연결, 정규 GUI, 실제 설치, 외부 호출은 미실행이다.
- 5da2d0b6 키트와 75158f00 준비본 등을 포함한 36개 보존 파일은 전후 일치했다. 합성 HWP SHA-256 01fa85048a4095d8e62c82d70085a5d1e986186c06fa115199b156fdf73e79ee, HWPX ed745c53062ea830f0c2468f0c1689638b671be0015314ee968d446cf3beec32, 합성 업무 원본 a8c9de70f3106e27da226af5ae7d9579d40707b288a5c0c6e00013c69f0f8d65도 보존했다.
- 47차 앱 기본 준비 소스 4f1dc687e691e53fab0280ec3b43b4d9651f020b와 제품의 apps/engine/scripts/NATIVE-GIX-NOTICES.md 차이는 0이다. 실제 6/6 앱 실행 소스 70dde698b5a8c98e695a6484374313761c6b457b와는 engine/rhwp-wrap/src/rhwp/body_fonts_hwp_proof.rs 한 파일만 다르다. 확장 소스의 HWP 라틴 run 증명 시험에서 DocInfo 비교는 통과했고 Section0 원시 스트림 비교는 종료 101로 실패했다. 이 시험과 HWP 신규 글꼴 메뉴는 제품에 없다. 이 제품의 기존 변경은 HWPX 대표 한 슬롯을 지원한다. [47차 별도 실제 실행](nr-26-batch47-windows-plan.md) (eec6e33ad).

저장소 루트에서 build/nr25/release-e2b459cd의 build.ps1 및 check-and-zip.ps1을 새 출력으로 복사해 폐기 TEMP·TMP·APPDATA·LOCALAPPDATA에서 순서대로 실행하고, 게시본 CLI를 코퍼스 검수기에 전달한다.

| 파일 | 바이트 | SHA-256 |
| --- | ---: | --- |
| `kit/Install-NativeEditorPortable.ps1` | 5558 | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| `kit/New-NativeEditorAssociation.ps1` | 5084 | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| `kit/Package-NativeEditor.ps1` | 14845 | 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6 |
| `kit/package/Cargo.lock` | 80519 | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| `kit/package/engine-source.json` | 57745 | d6dac3baa7e2b64ce44cfecb2e7d0c1f2a60c1c8bc2bb89e804ea3a44d2b9293 |
| `kit/package/jueony-doc.exe` | 64871936 | e34b6820da8171702292dd806f75c55839edff3f838334ff42c64567a1b31791 |
| `kit/package/jueony-editor-native.exe` | 70941696 | 0152303dc587d24f1fbc6abe7fe2227b2d592c93cc05d3e359c79aa45c5b33ed |
| `kit/package/jueony-workspace.exe` | 64499200 | f6f750594b1faca92d79eabecf35dd1033b922838342ee71c43a2bf287be7d65 |
| `kit/package/LICENSE.txt` | 8289 | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| `kit/package/native-build.json` | 484 | 26bdf63f72737403c7f67366a3a9ece5d806feddad64db9e5633f9969c17127f |
| `kit/package/NATIVE-GIX-NOTICES.md` | 14959 | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| `kit/package/package.json` | 2926 | e490c9a2d683165f05b1cac9a6a8984e8af382c6d00c56c1375690f0b285e516 |
| `kit/package/rhwp-LICENSE.txt` | 1093 | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| `kit/package/rhwp-THIRD_PARTY_LICENSES.md` | 13411 | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| `kit/package/Rust-COPYRIGHT-library.html` | 425661 | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| `kit/package/svg2pdf-LICENSE-APACHE.txt` | 9899 | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| `kit/package/svg2pdf-LICENSE-MIT.txt` | 1055 | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| `kit/package/svg2pdf-NOTICE.txt` | 79985 | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| `kit/package/THIRD_PARTY_NOTICES.md` | 4594 | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| `receipt.json` | 484 | 26bdf63f72737403c7f67366a3a9ece5d806feddad64db9e5633f9969c17127f |
| `release.log` | 18585 | 58089fb34dc9b41cae59e7667941d420b9899e3cc8522560573d1b5c705ad330 |
| `zip.log` | 2290 | 658a03159765a7e5f7df64e8d03cba72ebb2ff6983533a800e1cf930a25996c0 |
| `corpus.log` | 3299 | f3dc970131e5811ed4eeb7dc5ead00a8024567e7a7834906108ffcd35f020010 |
| `preserved.log` | 387 | 379577196512cab35c028ee916d26309ad8b989205c83fc36157399ec43061b5 |
| `wait.log` | 62 | b07ea2cc5063d33ad541c883a2da9a66880e7f4968363410927a913355d15cb2 |
| `sample.pdf` | 12165 | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |
| `approval-reference-corpus/corpus.json` | 3299 | f3dc970131e5811ed4eeb7dc5ead00a8024567e7a7834906108ffcd35f020010 |
| `Jueony-0.1.0-win-x64-portable-e2b459cd.zip` | 77536145 | e2c3394946669c297b74dfffe7bd8f989a5ebf830fa12371ad15229d8acc3703 |
| `build.ps1` | 4253 | aa761971277db53ece632a0107f60c3b68cc6fb594cac28175140d34b932ab46 |
| `check-and-zip.ps1` | 1139 | aea30fd13ce806c6af3d978552c1d6dd0f2971d0831375965912a86e62d509b0 |
