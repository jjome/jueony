# NR-21/NR-24 인용 기반 본문 치환의 독립 승인 포트

기준 2bb42da2. 기존 Native 인용의 명시 전송 승인과 WindowAgentReview의 단일 현재 선택 치환을 결합한다. 발췌는 기존 ModelReferenceData로 반환하며 등록 ID·파일 ID·SHA-256·좌표 증명과 편집 대상은 앱 내부 상태에 남긴다. 모델의 합성 반환은 사용자가 선택한 슬롯 0의 단일 본문 문자열로만 받는다. 별도 편집 확인이 없으면 적용 객체가 생성되지 않는다.

적용 전 탭·편집기·리비전·선택을 다시 확인한 뒤 등록 출처와 업무 상태를 재검증한다. 원본 핸들과 기존 업무 활성화 가드를 적용이 끝날 때까지 보유한다. 일반 참고 자료 응답, A017 컨트롤러, 공급자 요청 및 Win32 메뉴는 변경하지 않았다.

Windows GNU 기존 공식 엔진 및 Git 이력 의존성 캐시에서 앱 라이브러리와 R10 표적을 링크했다. `citation-r10.exe --exact approved_citation_body_edit_rejects_stale_source_before_mutating --nocapture --test-threads=1` 1건 통과. 실제로 인코딩한 합성 HWP/HWPX 각각 편집 취소, 동일 바이트 교체, 연결 해제, 다른 탭, 개정 변경, 정상 치환·한 Undo를 검증했다. 디스크 원본과 대상 바이트는 보존됐다. 기존 `r10_context_permission_and_review_lifetime`도 합성 포트로 1건 통과했다. 로그 위치는 build/nr21-citation-approval/r10-result.log와 r10-regression.log다.

Win32 메뉴 후속에서는 전송 승인 및 모델 설정 저장 순서를 조정해 확정된 업무 세대를 포트에 넘겨야 한다. 현재 포트는 업무 개정이 변경되면 보수적으로 거절한다. XLSX 편집 증명 연결, 명시 저장 뒤 Git 이력 검증, 실제 메뉴·모델 왕복은 미검증이다. 실제 외부 계정과 네트워크를 사용하지 않았다.
