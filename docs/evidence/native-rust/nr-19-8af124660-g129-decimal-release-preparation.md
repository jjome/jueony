# NR-19 G129 정식 DOCX 십진 번호 검수 준비

소스 기준 8af124660c35ed7529abc48a21741f1e6d49e7ce. 검수 대상 제품 영수증 4bde1a73077857d6b1cbd5c802e2eba786611eba와 257패치 엔진. cf629373e 및 6b05e981e의 정상 단일 십진 시작값 7과 startOverride 9를 각각 합성한다. 정식 CLI의 지문은 빌드 담당 영수증으로 받아 입력한다. 스크립트는 바이너리와 패키지의 CLI 해시 및 엔진 패치 수를 대조한다. 지정 제품 커밋 자체는 외부 빌드 영수증에서 확인한다.

폐기 Windows Known Folder의 PowerShell 7에서 실행한다.

~~~powershell
& ./docs/evidence/native-rust/nr-19-g129-verify-decimal-release.ps1 -Cli $receiptCli -CliSha256 $receiptCliSha -Directory build/g129-release-check/official
~~~

review-docx의 번호·고지·원본 해시, 잘못된 승인 실패와 대상 미생성, 승인 import-docx, inspect 재열기와 HWPX XML의 정확한 한 문단, 기존 대상 및 양쪽 바이트 보존을 확인한다. 모드별 stdout/stderr가 새 출력 폴더에 남는다.

현재 스크립트 구문과 -PrepareOnly가 통과했다. build/g129-release-check/prepare.log SHA-256 79648af7ad74503d69248bf7ca3076b7a921a60a8a371f4830dbd9bbb9ec0adc. 잘못된 CLI 지문을 전달한 음성 시험은 실행·출력 디렉터리 생성 전에 거절됐다. 정식 CLI 산출물과 신뢰 SHA 인계 대기이며, 기존 CLI나 다른 제품을 대상으로 변환하지 않았다.
