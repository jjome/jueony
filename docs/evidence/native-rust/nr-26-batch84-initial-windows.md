# NR-26 84차 최초 Windows 검수

**컴파일 차단, 지정 6건 미실행.** 승인 제품 `f58fdf0bcf0d02a9da7883b641920e6887283169`, 동결 소스 `7800ec01c65a6837f16199405a69631ab2d2d116`, 트리 `dcc5147c870daef0a0431809143be1adb3231bb7`. 공식 rhwp 257 `ccf528d99a449241`, Windows GNU release offline/locked/jobs 1. 80차 교정의 컴파일 캐시만 재사용했다.

일반·격리 전체 타깃 타입 검사에서 각각 종료 101. 공통 최초 오류는 `window_agent_review.rs:1255:91`의 `E0599`다. `current_paragraph_tabs()`의 `DocumentError`에 `Display` 구현이 없지만 오류 매핑에서 `to_string()`을 호출한다. 격리 앱 링크와 등록 조회를 생략했다. A016, A030의 배경·탭·실선, R04·A026 빈 구역 관련 표적은 모두 런타임 미도달이다.

원시 경로 `build/nr26/batch84`. 소스 아카이브 SHA-256 `774c66d99d1ebdb767d22ca75b9ce7d65c86a25eff71c88b68858db2aef8f705`, 일반 타입 로그 `27451452d337bbe0ddb2c485812f1a5bca46b91af90f0d4de2a92bdd3738c80f`, 격리 타입 로그 `397670769944df9af7fcea0d60614e9adb50e121a6a7dbd246fde89af6e6b9d7`. 이전 보존 자료 435개의 전후 SHA-256이 일치했다.

최초 자료 17개는 작업 저장소 `build/nr26/preserved-batch84-first-compile`에 지문 대조 후 보관했다. 후속에서는 탭 읽기 오류에 기존 로컬 메뉴의 메시지 변환을 적용해 같은 표적을 재실행한다.
