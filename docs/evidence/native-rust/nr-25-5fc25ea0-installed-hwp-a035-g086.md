# NR-25/26 5fc25ea0 정규 설치 HWP 동의 취소

제품 `5fc25ea0a6cd18f0a3526c350234d4faf8925bfa`, 준비 엔진 `14adbbf83c779371`(255패치). 2026-11-25에 키트의 `package.json`과 실행 파일 3종, 그리고 설치 실행 파일 3종을 기존 영수증과 대조했다. 매니페스트 SHA-256은 `e2610074d626e12f890e0e073ff9eebcfe595c490451222f787cd571d78ba5c4`, GUI는 `c0feefc04080dcc83dbe9e28630bc591499348bc22e9853eb5c8af8c2b670324`다. [설치 지문 전체](nr-25-5fc25ea0-installed-proposal-consent.md)

- **A035 `1645` PASS.** 고정 합성 HWPX 표를 설치 CLI로 HWP로 변환했다. CLI가 HWP 1쪽, 표 1개, 셀 4개를 보고했다. 정규 GUI에서 셀 문자 캐럿을 놓고 빈 행 추가 제안의 외부 전송 동의 창까지 이동해 취소했다. 합성 HWP SHA-256은 `38d4c78a2d83f8968fe7ca3d0065997567894228ddee2091d6d23bfd0d656cd5`다.
- **G086 `1702` PASS.** 고정 합성 HWP에서 `총사업비`를 선택했다. 정규 동의 창에서 목적지와 선택 원문을 확인한 뒤 취소했다. 합성 HWP SHA-256은 `b749862bbb2f58f307e23126cc7fdeed838342c316e0731d4afc7f1aadaf4d5d`다.

두 실행에 새 폐기 프로필을 각각 사용했다. 동의 창의 공개 문구에 Windows 절대 경로 또는 파일 URI가 없었다. 운영 전송을 승인하지 않았고 응답 창과 자격증명 디렉터리도 나타나지 않았다. 원본·작업 사본·합성 업무의 해시가 유지됐고 실행·편집기 모두 종료 코드 0이었다. A036 HWP, 응답·편집 적용, G091 재시도는 미실행이다.

재현은 `Verify-NativeInstalledPreviews.ps1 -Probe Candidate -Hwp -ConsentMenu 1645 -ConsentCellPoint 148,138` 또는 `-ConsentMenu 1702 -ConsentSelection 총사업비`에 고정 소스, 설치 폴더, GUI SHA-256, 새 스크래치와 해당 `-ConsentDocument`를 지정한다. `build/task17/5fc25ea0/a035-hwp.log` SHA-256은 `e4e35dd5068065bcba602e804a5a1f7c5f22682f300dc1c7f7cd7a423a2bb4df`, `g086-hwp.log`는 `814bf05669e8eb7e78e929fa328183b78935a96f2a24a9bb8ae00752f8b33e7a`다.
