# R14 기존 이관과 자격증명 경계

기준 9b911e8b6. 업무 CLI는 명시 v1 내보내기에서 업무·채팅·메시지만 가져온다. 시작 보기와 업무별 반복 치환 정의는 각자의 v1 파일과 저장소를 사용한다. 네이티브 문서별 보기 재시작은 기존 테스트에서 별도로 확인하며, 구형 탭 세션 전체와 자격증명 이관은 지원 범위에 포함되지 않는다. 세 파일 포트의 입력 스키마는 알 수 없는 필드를 거절하며 CredentialStore를 호출하지 않는다. 기존 네이티브 자격증명 유지 동작과 구형 자격증명의 실제 승계는 구분한다.

native_workspace_import의 mixed_legacy_imports_preserve_workspace_and_document_selection_after_restart에 폐기 프로필의 합성 키 저장소 마커를 추가했다. 정상 업무·보기·매크로 가져오기와 재시작 후 마커 바이트 보존, 가짜 credentials 필드가 든 입력 거절과 모듈 스냅샷 보존을 단언한다. 실제 값, 실제 저장소나 CredentialStore 동작을 시험하지 않았다. 제품 로직 변경 없음.

git diff --check 통과. 읽기 전용 #17 메타데이터 재사용 시도는 E0463으로 실패했다. 로그 build/r14/type.log. 새 링크·실행은 하지 않았다. 표적 이름은 mixed_legacy_imports_preserve_workspace_and_document_selection_after_restart다.
