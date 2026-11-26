# NR-19 G129 이미지 쪽 PDF의 원본 교체와 승인

소스 기준 7c0172675b0d18192453f9481d3c55fd001d3fbd. 정식 257패치 7942101f CLI의 SHA-256 cfa1ccb51f6a81f55718e5932b6f1c821ab5dd8b78f1bc2e4eac1b16aa7438aa를 확인했다. 두 기준의 pdf_copy, pdf_reference, CLI PDF 연결과 래퍼 페이지 나눔 파일에 차이가 없다. PDF 텍스트 승인 경로만 실행했다. 별도 OCR 포트는 호출하지 않았다.

합성 두 쪽의 첫 쪽에는 Only extractable page, 둘째 쪽에는 실제 이미지 XObject 하나가 있다. 검토 후 같은 경로를 이미지 픽셀만 다른 합성 PDF로 교체했다. 독립 Poppler 추출 텍스트 지문은 동일하고 PDF 바이트는 달랐다. 예전 검토 계획의 import-pdf --accept-text-loss는 종료 1, reviewed plan 불일치, 대상 미생성을 확인했다. 새 review-pdf에서 다른 계획 SHA, 원본 두 쪽, 추출 불가 둘째 쪽 및 No OCR 고지를 확인했다.

새 계획 승인으로 새 HWPX를 생성했다. 실제 inspect는 두 쪽, section0.xml은 첫 쪽 텍스트와 Poppler가 추출한 후행 빈 줄, 둘째 쪽의 빈 pageBreak=1 문단을 유지했다. 최초 검수기의 두 문단 단언을 교정해 기존 계약의 후행 빈 줄도 확인했다. 동명 대상 재시도는 TargetExists였고 원래 PDF 백업, 승인된 교체 PDF, 첫 HWPX 바이트가 그대로였다.

| 파일 | SHA-256 |
| --- | --- |
| 검토 당시 PDF | 7849074b0c894731d1bff8ec44ddb1789abc1c369d624fd3d5e7dc5514a25ced |
| 교체 PDF | d378f7ea0f458ebc22479308ea0a38f7494fc8110813cf03985f837a7ac8ef99 |
| HWPX | 64395ea1ef18f91b79b00c4dcd3e91bc92e041657942dfd491e4152a5cbd423c |
| verified.log | 9b44cb6c9e92c60607e34982abd974f2f6449241569318db491b57d4ca07f9c7 |

작업트리 build/g129-pdf-swap/verify.ps1 -Cli <기존 CLI 절대 경로> -PdfToText <기존 Poppler 절대 경로> -Directory <새 빈 절대 경로>로 재현한다. verified에는 원시 파일과 CLI 단계별 출력이 있다. 기존 경계가 통과해 제품 코드는 유지했다. 가장 좁은 미검증 조건은 변환이 승인된 스냅샷을 읽은 직후부터 발행 직전까지의 동시 경로 교체다. 이 검수는 검토와 import 호출 사이에 교체했다. 새 링크, GUI, OCR, 외부 자료는 사용하지 않았다.

프로젝트 작업 폴더의 `build/g129-pdf-swap-7c01`에 실행기, 시료 16개와 검증 로그의 사본을 보존했다. 표의 네 SHA-256이 사본에서 모두 일치했다.
