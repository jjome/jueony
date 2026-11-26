# NR-19 G129 정식 CLI 두 문단 번호 검수 준비

기준 389f035f531955d58ee9032127219a3af07219c1. 기존 정식 CLI 검수기에 -Pair를 추가했다. 같은 numId 4와 레벨 0의 Item Alpha, Item Beta를 인접 문단으로 생성한다. 단일 십진 시작은 7이고 대조는 같은 두 문단에 startOverride 9를 넣는다. 일반 단일 문단 모드의 두 합성 ZIP은 이전 SHA-256과 일치했다.

새 릴리스 제품 커밋과 CLI 지문을 인수한 뒤 폐기 Windows Known Folder의 PowerShell 7에서 아래와 같이 실행한다. 제품 커밋은 빌드 영수증에서 가져오고, Git 조상 관계, 바이너리 지문, 패키지 CLI 지문과 엔진 257패치를 대조한다.

~~~powershell
& ./docs/evidence/native-rust/nr-19-g129-verify-decimal-release.ps1 -Pair -ProductCommit $receiptCommit -Cli $receiptCli -CliSha256 $receiptCliSha -Directory build/g129-pair-release/official
~~~

정상은 검토에서 첫 번호 7과 7·8 보존 고지, 새 사본에서 7. Item Alpha 및 8. Item Beta의 문단별 순서를 요구한다. override는 검토에서 null과 두 문단 누락 고지, 사본에서 원래 문단 텍스트를 요구한다. 두 사례에서 잘못된 승인 및 기존 대상 거절, 엔진 inspect 재열기, 원본과 기존 대상 SHA를 단언한다.

-Pair -PrepareOnly 및 기존 -PrepareOnly 통과. build/g129-pair-release/prepare.log SHA-256 29584726f4614a733ea222cb317743f4f9f57f7266311336056315cec951cdb4. 준비 정상 DOCX SHA-256 ee06b3aee509529f44757df9e0bd444e23161be1015fa2456b1ec82ab5f0dc0a, 대조 f14637d6fc420f4dcc8512c8043ec8695080b03d053c359a4aa965d9f9fe8ef4. 이전 4bde1a730 제품 영수증은 CLI 경로 접근과 출력 생성 전에 거절했다. 정식 새 CLI 검수는 인계 대기다. Rust 링크와 GUI 실행은 하지 않았다.

## 정식 257패치 CLI 실검수

제품 7942101f465ceb94173dd0b8ee363cae49786e65, 공식 엔진 ccf528d99a449241(257패치). 매니페스트 SHA-256 e070193f6647d1e2c3f646f4136c95b12027f1f85d5e9df1cd7c2c54dfd16fbc 및 CLI SHA-256 cfa1ccb51f6a81f55718e5932b6f1c821ab5dd8b78f1bc2e4eac1b16aa7438aa 일치. 위 명령에 해당 영수증과 build/g129-pair-release/official을 넣어 폐기 프로필에서 실행했다.

| 합성 사례 | 재열기 문단 순서 | DOCX SHA-256 | HWPX SHA-256 |
| --- | --- | --- | --- |
| 같은 목록의 연속 두 문단 | 7. Item Alpha → 8. Item Beta | ee06b3aee509529f44757df9e0bd444e23161be1015fa2456b1ec82ab5f0dc0a | cfe2b3aa52f30c4c613ee81403a70a05e9a53eb079143b9705543b5842efa0eb |
| startOverride 9 | Item Alpha → Item Beta | f14637d6fc420f4dcc8512c8043ec8695080b03d053c359a4aa965d9f9fe8ef4 | 1333671b8be8d130b31fef17c7ab62ad5057f5481491f0b1e09601673093d773 |

두 사례 모두 검토에서 명시 번호 문단 두 개와 원본 SHA를 확인했다. 정상은 prefix 7 및 7·8의 일반 텍스트 보존 고지, 대조는 null 및 두 번호 누락 고지를 반환했다. 잘못된 승인으로는 파일이 생성되지 않았고, 승인 저장 후 inspect에서 한 쪽 HWPX를 다시 열었다. XML에서 위 순서와 문단 두 개를 확인했다. 기존 대상 재시도는 종료 1이었고 원본과 기존 대상 해시는 유지됐다.

원시 DOCX·HWPX와 CLI 단계별 stdout/stderr는 build/g129-pair-release/official에 있다. 요약 official.log SHA-256 fd3481b234307b997aaE41aa3fe0025b54ff81bb2d924a728372605e48575e23. 패키지는 읽기 전용으로 사용했다. 새 링크와 GUI 실행은 미실행이다.
