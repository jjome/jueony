# NR-17 사용자 지정 버전 라벨

기준 `ba3c61de4e7fa17895aed11e5d02a64769409ef2`. 제품 `WorkspaceHistory::label_version(document, format, id, label)`로 정확한 이벤트에 이름을 붙인다. `version_by_label`은 원래 `Version`을 반환하고, `labeled_versions`는 표시할 UTF-8 이름과 원래 이벤트를 함께 반환한다. 이름은 문서·형식 안에서 최대 120 UTF-8 바이트이며 공백만 있는 이름과 제어 문자를 거절한다.

라벨은 원본 버전과 분리된 Git ref와 제한된 메타데이터 blob으로 저장된다. 메타데이터는 원래 이벤트 ref의 이름과 Git 객체 ID를 보관한다. 등록 직전에 같은 저장소·문서·형식의 정확한 `VersionId`를 확인한 뒤 기존 이력 쓰기 잠금과 Git의 새 ref 전용 트랜잭션으로 게시한다. 같은 이름과 같은 ID 재시도는 성공하고 다른 ID는 `LabelExists`다. 원본 ref가 교체되면 라벨 조회는 해당 이벤트를 반환하지 않는다. 원본 버전 이름·날짜·이벤트 ID·바이트를 유지한다. 현재 pack의 범위는 문서 이벤트 객체이며, 별도 라벨 ref와 loose 메타데이터는 그대로 남는다.

Windows GNU 1.93.1, 고정 오프라인 기존 캐시를 사용했다. `build/rhwp-wrap/nr17-history-label-ba3c61de`의 `gix-test.ps1`과 `library-test.ps1`로 재현한다. 빈 PATH에서 `native_versions.exe --test-threads=1`은 8건 통과, 2건 제외였다. 제외 항목은 호스트 Git CLI 비교 및 부모가 별도 프로세스에서 실행하는 readback worker이며 후자는 부모 표적에서 통과했다. 한글 목록·조회, 같은 이름의 동시 경쟁과 동일 이벤트 재시도, 교차 업무·문서·형식 거절, 동일 blob의 서로 다른 이벤트, 교체된 이벤트의 거절 및 실제 pack 전후 원본 스냅샷 바이트를 확인했다. 제품 라이브러리 `document_history::tests::native_workspace_history` 1건도 통과했다. 실행 로그는 `native-versions.log`, `library-test.log`다. 전체 앱 링크·이력 선택기·복원은 이번 검증 범위 밖이다.
