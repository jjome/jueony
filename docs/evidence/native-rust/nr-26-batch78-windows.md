# NR-26 78차 Windows 검수

검수 소스와 대조해 줄 번호 `7cfd4e48f`, 표 구분자 `886ffeb17`, 쪽 테두리 `8cf00c372`를 로컬 `main`에 반영했다. F2 쓰기 차단은 이전 조합 시작 단언을 교정하고 두 표적을 다시 실행할 때까지 보류한다. 작업 저장소 `build/nr26/preserved-batch78-verification`에 두 최초 실패를 포함한 검수 파일 85개를 지문 대조 후 보관했다.

기준 `f8c6b1711b1b211c4de2b0b23aa2b96725c28a54`, 검수 소스 `0237bc42cda138d76d1a2e80db0de61576b5a3c7`, 트리 `e0a6b7037a8e12cddd504729218c2649d673bdeb`. 77차 캐시의 독립 사본과 공식 rhwp 257패치 `ccf528d99a449241`을 Windows GNU release offline/locked/jobs 1로 사용했다. 일반·격리 전체 타입 검사, 일반 파일 시험 EXE 두 개 및 격리 앱 EXE 한 번의 순차 링크가 모두 종료 0이다. 격리 구성은 `native-isolated-desktop-tests,model-loopback-tests`다.

| 범위 | 통과 | 확인 |
| --- | ---: | --- |
| 일반 파일 | 2/2 | 줄 번호 쪽·구역 재시작 및 재열기, 쪽 테두리 설정 왕복과 배경·줄 번호 유지 |
| 격리 줄 번호·테두리 | 2/2 | 메뉴 취소·거절·HWPX 저장 및 테두리 적용·취소 |
| 격리 표 변환 | 3/3 | 명시 구분자, 탭 구분 텍스트, 표→텍스트 양형식 왕복 |
| 격리 G091 | 0/2 | 합성 UTF-16 커밋 범위와 기존 WM_CHAR 한글 대조가 공통 준비 단계에서 실패 |

등록명을 확인해 9개를 각각 `--exact`로 실행했다. 줄 번호·테두리 메뉴는 각각 단일 실행 기록, 표 변환 3개와 G091 2개는 각각 부모·자식 실행 기록이 있다. G091 두 자식은 `src/window_table_caption_test.rs:4089`의 `assert!(service.start().unwrap())`에서 실패했다. 합성 TSF 시작 호출은 오류 없이 false를 반환했고, 그 뒤의 입력·커밋 대조까지 도달하지 않았다. 두 자식과 부모 모두 종료 101. 다른 격리 표적은 모두 종료 0이다.

원시 경로 `build/nr26/batch78`. `results.json`에 전체 등록명, 명령, 실행 기록 수, 종료 코드와 stdout/stderr 지문을 남겼다. 소스 합성 시료 62개와 77차 원시 자료 30개의 SHA-256은 실행 전후 일치했다.

| 증거 | SHA-256 |
| --- | --- |
| 소스 아카이브 | `680684b386c477cdc4352c7e4e089ebc24f6d578ee0cacdb165d3125cc1d6c63` |
| 결과 JSON | `5157bb90e0ea8488d57ece9a96e5c488f32b3baa945684714d8a77596ba874b6` |
| 격리 앱 EXE | `142fe6fe306a12a1f770c9de1aece5e089f4cffc39af15f9afab02b7d0ecfb5b` |
| 일반 전체 타입 로그 | `8f8f6bce5a253daba5a879ca82c9256bc475b3203a77259f80fdd795e7a07103` |
| 격리 전체 타입 로그 | `cd1bf4458ec6e06da66dcb4af58afce52b99c0196873a49bc33d72f0c60fb56a` |
| G091 WM_CHAR stderr | `30ff0c9e655d221eba19720ff0c8d77f815d408afce7e0685961b918058a214e` |
| G091 UTF-16 stderr | `62b0fe7606dbd421672270cac9dd7e1a1b394c225a9906271a52b5ac7430ebb3` |
