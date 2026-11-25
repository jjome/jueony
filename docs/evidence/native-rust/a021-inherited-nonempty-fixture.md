# NR-14 A021 상속 거절 시료 보정

기준 `4ea652304302371e3b753376f90190db0ebed90e`. `06b76286`의 격리 시험에서 마지막 상속 확인이 빈 선언으로부터 렌더 소유 주소를 얻는다고 가정해 실패했다. 생성 이후의 중복 거절과 별개다.

기존 `inherited-story.hwpx`의 비어 있지 않은 첫 구역 선언을 두 형식으로 열어 시험한다. 첫 쪽의 직속 주소, 둘째 쪽의 직속 선언 없음, 둘째 쪽의 렌더 주소가 첫 주소와 일치함, 둘째 쪽의 유효 본문 캐럿을 확인한 뒤 A021의 상속 재정의 거절을 요구한다. 제품 코드는 변경하지 않았다.

기존 라이브러리를 사용한 소형 진단에서 HWP/HWPX 모두 첫 구역·문단 0·제어 2의 머리말 `가😀다`가 둘째 쪽에 표시됐고 둘째 쪽 직속 주소는 없었다. 빈 선언만 추가한 별도 두 구역 시료에서는 HWP가 둘째 쪽 소유 주소를 반환했고 HWPX는 `None`을 반환했다. 이 차이는 해당 시료의 관측이다.

Windows GNU에서 `cargo check --offline --locked --bin jueony-editor-native --tests --features native-isolated-desktop-tests,model-loopback-tests`가 통과했다. 편집기 시험 바이너리의 새 링크와 수정 표적 실행은 보류했다.

작업트리의 `build/rhwp-wrap/a021-inherited-4ea65230`에 원시 로그가 있다. `diagnose.log` SHA-256은 `5dde66806b775a2e69bcd12a7220bc12cc0071ddc59d9b6281f2bc2f82f3eee4`, `type.log` SHA-256은 `9c85f6daf3d64f61e49385ef86dc83c9dd936237b9ac92de7cd7142a17f62115`이다.
