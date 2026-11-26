# NR-19 G129 정식 DOCX 십진 번호 검수 준비

소스 기준 8af124660c35ed7529abc48a21741f1e6d49e7ce. 검수 대상 제품 영수증 4bde1a73077857d6b1cbd5c802e2eba786611eba와 257패치 엔진. cf629373e 및 6b05e981e의 정상 단일 십진 시작값 7과 startOverride 9를 각각 합성한다. 정식 CLI의 지문은 빌드 담당 영수증으로 받아 입력한다. 스크립트는 바이너리와 패키지의 CLI 해시 및 엔진 패치 수를 대조한다. 지정 제품 커밋 자체는 외부 빌드 영수증에서 확인한다.

폐기 Windows Known Folder의 PowerShell 7에서 실행한다.

~~~powershell
& ./docs/evidence/native-rust/nr-19-g129-verify-decimal-release.ps1 -Cli $receiptCli -CliSha256 $receiptCliSha -Directory build/g129-release-check/official
~~~

review-docx의 번호·고지·원본 해시, 잘못된 승인 실패와 대상 미생성, 승인 import-docx, inspect 재열기와 HWPX XML의 정확한 한 문단, 기존 대상 및 양쪽 바이트 보존을 확인한다. 모드별 stdout/stderr가 새 출력 폴더에 남는다.

현재 스크립트 구문과 -PrepareOnly가 통과했다. build/g129-release-check/prepare.log SHA-256 79648af7ad74503d69248bf7ca3076b7a921a60a8a371f4830dbd9bbb9ec0adc. 잘못된 CLI 지문을 전달한 음성 시험은 실행·출력 디렉터리 생성 전에 거절됐다. 정식 CLI 산출물과 신뢰 SHA 인계 대기이며, 기존 CLI나 다른 제품을 대상으로 변환하지 않았다.

## 정식 257패치 CLI 실검수

제품 4bde1a73077857d6b1cbd5c802e2eba786611eba, 엔진 source ID ccf528d99a449241, 패치 수 257. 패키지 매니페스트 SHA-256 36f66a3662a552badf00e3c0af9b95ae4fe4e9b41c86db3b66757ac506519177, jueony-doc.exe SHA-256 c6bf9f3d18ceb5f2b382ea3ee6d5c87869fff5e482671fe5dabbc55bdcdac374를 인계값과 일치 확인했다.

| 합성 사례 | 재열린 HWPX 본문 | DOCX SHA-256 | HWPX SHA-256 |
| --- | --- | --- | --- |
| 정상 단일 십진 시작 7 | 7. Item Alpha | d1adceada53b87050870fe095715d87bae5f634600b87058d5047b5d70a62858 | d7a9d5167ed6d2d2b3745e28552b278ed1e35727e4a87881447887e9946aada6 |
| startOverride 9 | Item Alpha | eee6631636b2821fefb9253b311766b5bf25b6584a8e6dfde50d3533fb8d8bbe | a739bfdb1a2ad6013abb811dba3598eb03c43bbaeb8967c474bc9e956b46ed1d |

두 사례 모두 본문 문단 1개와 명시 번호 1개를 보고했다. 정상은 prefix 7과 일반 텍스트 보존 고지, 대조군은 null과 번호 누락 고지를 단언했다. 잘못된 승인 해시는 종료 1과 대상 미생성, 승인 저장과 inspect는 종료 0을 확인했다. HWPX 엔진 재열기에서 한 쪽, 저장 XML에서 한 문단과 위 문자열을 읽었다. 기존 대상 재시도는 종료 1이었고, 원본과 기존 HWPX 해시는 유지됐다.

원시 출력과 CLI별 stdout/stderr는 build/g129-release-check/official에 있다. 요약 official.log SHA-256 e1dcca4b09fc5f952bc5b10b58666afd725fb6d2b63f53061470c449e13cdd1e. 공식 패키지는 읽기 전용으로 사용했다. GUI 실행과 새 링크는 하지 않았다.
