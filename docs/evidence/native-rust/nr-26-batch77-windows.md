# NR-26 77차 Windows 검수

실행 소스와 일치하는 로컬 `main`에 이력의 문단 정렬 표시 `4630cdd98`, 양식 게시의 업무 결속 `5e676f06f`, 원시 HWP 계산 후보 증명 `2f79c637a`, 첫 저장 문서 세션 `5291ab562`를 반영했다. 검수 파일 99개를 작업 저장소 `build/nr26/preserved-batch77-verification`에 지문 대조 후 보관했다.

승인 코드 `0c6abc31a1a86e51064034c1185660ff655db10f`, 검수 소스 `94d3242a7da8dacbd452bc54458dca4e20748fe9`, 트리 `1e456c6d7e8113f07cccaa84773ee7515f2af02b`. 공식 rhwp 257패치 `ccf528d99a449241`, Windows GNU release, offline/locked/jobs 1. 76차 캐시의 독립 사본과 폐기 프로필을 사용했다. 래퍼, 일반 lib, 일반 앱, 격리 앱을 순차 링크했으며 각각 종료 0이다. 격리 앱은 `native-isolated-desktop-tests,model-loopback-tests` 기능 조합으로 한 번 링크했다.

| 실행 타깃 | 통과 | 범위 |
| --- | ---: | --- |
| 공식 래퍼 | 3/3 | N009 bound proof → CFB 후보 생성·재열기 → 기존 witness. 앞 두 표적은 각각 `--ignored --exact`. |
| 일반 lib·앱 | 3/3 | 현재 파일 바인딩 유무에 따른 N009 거절, N029 굵기·본문 요약 및 저장본에만 있는 문단을 넘기는 이동. |
| 격리 앱 | 6/6 | N040 승인된 새 경로 저장, R12 업무·루트 변경 사전 거절, 첫 일반 저장·취소, 실패 저장 후 양형식 재바인딩, 창 닫기 취소·저장 실패의 채팅 포커스 복원. |

모든 필터는 등록명을 확인한 뒤 `--exact`로 독립 실행했고 종료 코드는 모두 0이다. 실제 HWND를 여는 다섯 표적은 부모·자식에서 각각 1건이 기록됐다. 업무·루트 변경 사전 거절은 격리 앱에 등록된 비GUI 단위 시험 한 건이다. 전체 타입 검사를 별도로 실행하지 않았다.

N009 폐기 원본과 첫 후보, CFB 비교 증거 3개의 SHA-256은 후속 시험 전후 일치했다. HWP 원본은 `6edce8c3ee2498f02a934d41cd474dc39aace1baeb21d9a0e236da7d270c31a6`. 재생성 후보와 첫 후보는 모두 `9cfc59ded8611f26434a63cbd130ae6f35fafedd0bbbd96648534ddc8463851b`. 합성 입력 사본 8개 및 76차 보존 자료 14개도 실행 전후 일치했다.

원시 경로 `build/nr26/batch77`. `results.json`에 전체 등록명, 명령, 건수, 종료 코드와 출력 지문이 있다.

| 증거 | SHA-256 |
| --- | --- |
| 소스 아카이브 | `9b8993450f0a381cc837cff59122e34afc1f939be7c5ff84098e6f90cfeefe06` |
| 결과 JSON | `10508dc656239ea180fe84eeb704f9517402b138b03f21ecaf2dbcc2c3ed8f5d` |
| 공식 래퍼 EXE | `8e2caa7c7471945bf4127f4ad65cb99b8a4702a98e3b4f2b18089a2809cd89d8` |
| 일반 lib EXE | `47dbe2b1a8e0e32472a766ec5c39dac2d37230acf2f978a22cebc563606b02e1` |
| 일반 앱 EXE | `982744bfb5751398a2de9d4aad34d12f2ab3a694e500d28884664bd8fae38151` |
| 격리 앱 EXE | `39bf9cfa152c7fc2a68388cf67f67c8395f95685fd96a37a4c5c4e9dd09a51ff` |
