# NR-26 101차 Windows 및 정규 258 검수

기준 `eb47c204bfa2b42876f213c31713fb14fe786ef9`에 N042 정규 등록 `622b6dd2884d73b6ae1614b090c06b8662af4dd2`를 먼저 적용하고 지정 15개를 순서대로 적용했다. 16개 모두 충돌 없이 적용됐으며 적용 stable patch ID가 일치했다. 외부 패치 7개는 지정 SHA-256을 확인했다. 최초 동결 `4079573eb17cee669ba13b9cab9228e89647bc92`, 트리 `d9a9945237a68bddef352b9c4e761bfe4e4fb449`.

최초 일반 타입은 종료 0, 격리는 종료 101이었다. N031 및 N021의 시험 콜백 캡처가 `fn` 포인터와 맞지 않았고, N021의 두 프레임 비교가 `Debug`를 요구했다. 두 시험 파일만 별도 커밋으로 교정해 동일 시나리오와 동등성 단언을 유지했다. 재검수 소스 `852255e3908964722f99b0c7ea646a6aea19f1f7`, 트리 `68cc9c7f6d08ce81241d842017b50eaa631fb155`.

재검수의 일반·격리 전체 타입, 격리 앱·Windows lib·N042 파일 시험 링크 각각 종료 0. 세 소유 산출물은 교정 product 경로에서 `fresh=false`였다. Windows GNU locked/offline/jobs 1 및 기존 단일 mutable target을 사용했다. N011 Shell은 제한 90초 안에 종료했다.

| 범위 | exact 통과 |
| --- | ---: |
| G114 PNG 및 저장소 | 4/4 |
| N040 양식 승인 및 제목 | 2/2 |
| N009 HWP/HWPX | 2/2 |
| N031 읽기·적용 | 2/2 |
| G083 HWND 및 lib | 2/2 |
| N021 사각형·쪽 나누기 | 2/2 |
| N011 스타일 Shell | 1/1 |
| N044 checkpoint 재시도 | 1/1 |
| R04 사각형·레이아웃 오류 매핑 | 2/2 |
| N042 정규 258 출력 | 1/1 |

총 19건은 각각 등록명 exact의 실제 1건, 종료 0이었다. G083 선택 승인 대조의 최초 격리 앱 목록 미등록은 원시에 남기고, 정규 라이브러리에서 실제 등록을 확인해 같은 소스로 1건 실행했다.

정규 준비 source ID `bc7528ec27af3a28`, 258개 패치, 매니페스트 SHA-256 `d7bc87b768f4564cd515e2c1bd19cb04301813a932e59514595370046a5a88f2`. 준비 원본·폐기 복사본의 2,118개 전후 지문이 일치했으며, 매니페스트 외 2,117개 파일은 B100 오버레이와 일치했다. N042의 HWP/HWPX 저장·미리보기·인쇄 worker 입력 PDF 총 6개가 각각 대응 B100 PDF SHA-256 `74022453661076bc3f1b0596cd68a3d58eeda203ba38cfe2a796005eba208d78`와 일치했다. 정규 Windows 의존 그래프 `cargo tree`는 추가 빌드 없이 종료 0이었다.

초기 `build/nr26/batch101-windows`에 패치 적용 기록과 타입 로그가 있다. 교정 결과의 실제 표적명, 개수, 종료 코드, stdout/stderr 지문과 PDF를 포함해 148개를 `build/nr26/preserved-batch101`에 원본과 지문 대조 후 보관했다. 이전 증거 1,984개와 고정 시료 전후 지문이 일치했다.

| 증거 | SHA-256 |
| --- | --- |
| 후보 provenance | `bc88078b4022e4c9cff8fdae0fd40c64565e4e1251d0d2a51dc963611f8df1ba` |
| 최초 격리 타입 로그 | `cfb0ca8cb3255504843ed07e84dfc9b1b8e40839e878fced10ec5b0d7e2183ac` |
| 교정 patch | `4093d2302b01818c6f0e1e8589b09a8ea9ca8fe76847d875897440bd88423619` |
| 교정 product tar | `a82924055fbbc6fdede6084f467585238ae03c6c9a21404966526f96238d15a4` |
| 정규 258 인벤토리 | `1189193d5f1df29948ec95281534c36c6d6bb80b2669ce41b755e2fdb0d037a0` |
| exact 결과 | `37daf6223d5a970c8e5a32524602c4ec4f0259483bf64d48afdca1cb42e1e736` |
| PDF 비교 | `19e764b9411150f1d05cf851a829c7473f7ed6f787205a0030e7a3682fd25eaf` |
| 정규 Windows 그래프 | `4053e3e5fbb0d4de3a5bb0a5172809718d505b8ba575f44b5222e7b876ea3fcf` |

## 실제 실행 파일의 양형식 시작과 PDF

101차 PDF 통합 시험을 준비할 때 함께 링크된 `jueony-editor-native.exe`와 `jueony-doc.exe`를 지문 확인 후 폐기용 경로에서 실행했다. 실제 편집기 진입점과 문서 인수를 사용했으며 해당 빌드는 검수 시간을 줄이기 위해 엔진·래퍼·앱의 최적화 수준을 0으로 설정했다.

- 편집기의 합성 HWP·HWPX가 각각 기대한 창 제목으로 열리고 정상 종료했다. 두 문서의 복사본과 원본 바이트는 유지됐다.
- 실제 `jueony-doc export-pdf` 두 실행이 종료 0이었다. 출력 PDF는 양형식 모두 100차 기준 `74022453661076bc3f1b0596cd68a3d58eeda203ba38cfe2a796005eba208d78`과 일치했다.

검수 영수증 `build/nr26/b101-exe-43f84438/smoke-receipt.json` SHA-256 `f7a91e7ae0e330d887546b0ef62cf088dd924a03b7222e72ac0618e5deaabd3a`.
