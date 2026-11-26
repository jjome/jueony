# NR-25 / N045 글꼴·고지·선택 OCR 사전 검사

검사기 기준 469692cf067bbdbe42857a356ee5a6a39491faee. 전용 작업트리에서 수정 전 scripts 경로가 이 기준과 동일함을 확인했다. 기존 Poppler 미동봉 합성 기본 키트에 합성 고지·폰트·OCR 파일을 붙였다. 외부 주소는 example.invalid이고 접속하지 않았다.

기존 검사기는 https://example.invalid/ocr#documentation을 문서 참조와 서비스 주소로 모두 승인했다. 실제 HTTP 요청에는 fragment가 전달되지 않으므로 서비스 목적지 선언에서 fragment를 거절하고, 문서 참조에는 허용한다. 고지·글꼴·OCR의 공개 역할이나 필수 규칙을 추가하지 않았다.

이 조합에서 부속 자산 3종과 문서 참조는 승인됐다. 같은 URL을 service로 바꾸면 Service URL must not contain a fragment.로 거절된다. OCR 파일만 빠지면 주소 검사에 앞서 Required institution asset is missing: institution/ocr.bin이 나온다. OCR 파일과 인벤토리·역할을 함께 생략하면 글꼴과 고지를 확인한 상태로 통과한다. 서비스 선언에는 fragment 없는 같은 주소를 사용했다.

~~~powershell
./scripts/test-native-editor-institution-kit.ps1 -ScratchDirectory build/nr25/n045-469692cf0-fragment/new-run
~~~

기존 14건은 수정 전후 통과했고, 추가 조합은 수정 전 기대한 거절이 없어 실패했고 수정 후 통과했다. build/nr25/n045-469692cf0-fragment/fixed.log에 결과가 있다. 검수는 파일·선언에 한정된다. 실제 OCR·폰트 사용, 서버 접속, 설치, 새 빌드 및 외부 배포는 수행하지 않았다.
