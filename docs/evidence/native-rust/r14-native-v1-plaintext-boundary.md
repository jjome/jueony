# R14 v1 호환과 평문 슬롯 거절

기준 9e7290078bb6f30c9887d4158d1b2f4e2ee4e5e1. nr-18-legacy-profile-import와 nr-18-r14-legacy-macros의 범위를 현재 코드와 대조했다. native_workspace_import는 명시적 v1 업무·채팅 JSON, v1 시작 보기, 업무별 v1 반복 치환 정의와 미지원 버전 거절을 대조한다. 문서별 보기는 별도 업무·문서 스냅샷에서 재시작 후 복원된다. 네이티브 열린 탭 및 복구는 별도 경로이며 구형 전체 탭 세션의 파일 이관은 지원 근거가 없다. 기존 혼합 시험의 credentials 필드 거절과 합성 키 저장소 마커 보존은 자격증명 승계를 입증하지 않는다.

새 model_credentials::tests::plaintext_at_native_slot_is_rejected_without_rewrite는 폐기 폴더의 네이티브 제공자 슬롯에 합성 평문을 넣고 공개 읽기에서 Damaged와 같은 바이트를 단언한다. 헤더 검사에서 거절하므로 이 입력은 DPAPI 복호화까지 전달되지 않는다. 제품 동작 변경 없음. 기존 tampered_and_mis_scoped_dpapi_files_are_rejected_and_preserved 및 current_user_key_restores_in_a_new_process와 구분한다. 구형 키 이관은 미지원이며 실사용 프로필 호환은 별도 검증 대기다.

git diff --cached --check 통과. 대형 링크·신규 런타임은 미실행. 실제 사용자 프로필·키·자격증명 저장소는 사용하지 않았다.
