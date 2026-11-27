# NR-25 aa5c7837 Windows 휴대용 키트

승인 소스 aa5c7837f99b1be3f1298eca389f98b96fefe455, 트리 de3061f9dd3c8d6b98d5fb478d4f45e7a9a8d0a4. c6303e4bf의 v13·A038·N038 포함, 73차 R10·G091 적용. 73차에서 실패한 N011 HWPX 및 N029 제품 변경은 소스 대조에서 제외됨을 확인했다.

공식 rhwp 257 ccf528d99a449241, Windows GNU release locked offline jobs 1. 8ebaa5c5 레시피가 가리키는 기존 검증 6cf9c673 캐시를 새 로컬 target에 복사했다. 테스트 feature를 인자로 전달하지 않았다. Cargo의 세 실행 파일이 모두 새 artifact였고 빌드·패키지·ZIP·CLI 검수는 종료 0이었다.

절대 출력 경로 C:/Users/jjome/.codex/worktrees/jueony-nr26-g019-n022/jueony/build/nr25/release-aa5c7837

| 파일 | 바이트 | SHA-256 |
| --- | ---: | --- |
| Jueony-0.1.0-win-x64-portable-aa5c7837.zip | 78030481 | 213ED27DC4854F6DB47B9AC49567CC7B96B27B3CB75C2DA5BF71958941757BB7 |
| kit/package/package.json | 2926 | 48E46CF1636BC6B38DE4867043BCF2187EE62BA08F9A77A4F269270FFBEC8CF8 |
| receipt.json | 484 | 8AD13039B38321232042605C1AA83C27B07824099BCC88DE9D66CB5664F4CAC9 |
| prepared-engine-manifest.json | 57745 | 51A72CACA05A4F5C6CC8EB43A2B6FB249E511ABA24DF3D6EB08B49EFB11F0390 |

ZIP 19개 파일 엔트리 개별 지문은 키트와 일치했다. 폐기 설치 경로 scratch-install/Jueony-0.1.0-win-x64의 16개 파일은 페이로드와 크기·지문이 일치했다. 세 PE의 machine은 x64였다. 설치 절대 경로와 런처별 지문은 installed.json과 launcher-metadata.json에 있다.

HWP/HWPX 각 1쪽 사본 저장과 재열기 inspect/audit가 일치했다. 원본 지문과 기존 출력은 보존됐고 덮어쓰기는 exit 1이었다. 양형식 PDF 1쪽 A4 595.28×841.86 pt를 확인했다. D2Coding 부재 경고가 있었고 글리프 시각 검수는 이 스모크 범위 밖이다. 합성 업무 CLI 두 업무 가져오기·격리를 통과했다. 이전 ZIP·시료를 포함한 보존 목록 50개가 모두 일치했다.

단독 GUI 탐침 한 번이 CreateDesktopW Win32 5에서 중단됐다. 편집기는 시작하지 않았다. 파일 연결·운영 설치·사용자 자료·실제 계정·외부 네트워크를 사용하지 않았다. 루트 복사용 절대 경로·크기·지문 목록 handoff.json의 SHA-256은 AC3E80358A5C164E269DF04CF7A441FC165041CCE970A02AAA515D98A336DA36 이다.

작업 저장소 `build/nr25/release-aa5c7837`에 ZIP·패키지 매니페스트·빌드 영수증을 복사했고 ZIP 19개 파일의 지문을 다시 확인했다. `verification`에 원시 검수 파일 25개를 보관했다. 최적화 빌드는 14분 47초였으며, 임시 설치의 매니페스트와 페이로드 15개를 각각 대조했다.

## PDF 시각 재검수

두 형식의 1쪽 PDF는 SHA-256 `ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef`로 같다. Poppler에서 A4 595.28×841.86 pt를 각각 144 DPI로 렌더링했으며 두 PNG가 바이트 단위로 일치했다. pypdf와 pdfplumber는 모두 `가😀기존나다`를 추출했다. 임베딩된 글꼴은 Batang과 SegoeUIEmoji다.

288 DPI 확대 이미지에서 이모지가 다음 글자 `기`의 획 일부를 가리는 현상을 두 형식에서 확인했다. 추출 좌표에서 이모지는 x 94.760–108.490 pt에 있고 다음 `기`는 x 99.760–109.760 pt에 있다. PDF 추출 좌표 자체는 글꼴 경계이며 확대 이미지로 실제 가려진 획을 대조했다. 자동 텍스트 검사는 통과했고 화면 글리프 배치는 결함으로 기록한다. D2Coding 경고는 함께 관찰됐으며 이 결함의 원인은 조사 중이다.

작업 저장소 `build/nr25/release-aa5c7837/pdf-visual-review`에 144 DPI 양형식 PNG, 288 DPI `detail.png`, 텍스트·좌표·지문 영수증 `comparison.json`이 있다. 144 DPI 양형식 PNG의 SHA-256은 `3a52222d06d38e2616e2a732d48b7f5796502dd417f4627a406f3db290521e8e`이고 확대 PNG는 `eb97964700737c62fba0165ae43d09ddd31414b1e9bc2cab8f664237d4a53b28`이다.
