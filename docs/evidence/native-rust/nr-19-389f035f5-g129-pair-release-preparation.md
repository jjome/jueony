# NR-19 G129 정식 CLI 두 문단 번호 검수 준비

기준 389f035f531955d58ee9032127219a3af07219c1. 기존 정식 CLI 검수기에 -Pair를 추가했다. 같은 numId 4와 레벨 0의 Item Alpha, Item Beta를 인접 문단으로 생성한다. 단일 십진 시작은 7이고 대조는 같은 두 문단에 startOverride 9를 넣는다. 일반 단일 문단 모드의 두 합성 ZIP은 이전 SHA-256과 일치했다.

새 릴리스 제품 커밋과 CLI 지문을 인수한 뒤 폐기 Windows Known Folder의 PowerShell 7에서 아래와 같이 실행한다. 제품 커밋은 빌드 영수증에서 가져오고, Git 조상 관계, 바이너리 지문, 패키지 CLI 지문과 엔진 257패치를 대조한다.

~~~powershell
& ./docs/evidence/native-rust/nr-19-g129-verify-decimal-release.ps1 -Pair -ProductCommit $receiptCommit -Cli $receiptCli -CliSha256 $receiptCliSha -Directory build/g129-pair-release/official
~~~

정상은 검토에서 첫 번호 7과 7·8 보존 고지, 새 사본에서 7. Item Alpha 및 8. Item Beta의 문단별 순서를 요구한다. override는 검토에서 null과 두 문단 누락 고지, 사본에서 원래 문단 텍스트를 요구한다. 두 사례에서 잘못된 승인 및 기존 대상 거절, 엔진 inspect 재열기, 원본과 기존 대상 SHA를 단언한다.

-Pair -PrepareOnly 및 기존 -PrepareOnly 통과. build/g129-pair-release/prepare.log SHA-256 29584726f4614a733ea222cb317743f4f9f57f7266311336056315cec951cdb4. 준비 정상 DOCX SHA-256 ee06b3aee509529f44757df9e0bd444e23161be1015fa2456b1ec82ab5f0dc0a, 대조 f14637d6fc420f4dcc8512c8043ec8695080b03d053c359a4aa965d9f9fe8ef4. 이전 4bde1a730 제품 영수증은 CLI 경로 접근과 출력 생성 전에 거절했다. 정식 새 CLI 검수는 인계 대기다. Rust 링크와 GUI 실행은 하지 않았다.
