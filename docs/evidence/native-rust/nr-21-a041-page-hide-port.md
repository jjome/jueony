# A041 HWPX 쪽 감추기 래퍼 포트

기준 c63c4bb202eeaaa67e7da92222f5e5828030a5e1. 준비 엔진 51a97fdb577378f1 Windows GNU 캐시를 사용했다. 기존 G059 삭제 계획의 소유 증명을 재사용한다. 지원 범위는 HWPX 일반 본문 한 구역, 최대 32쪽, 쪽마다 명시적 구분과 온전한 일반 문단 하나가 있는 문서의 내부 쪽이다. 이미 감추기 컨트롤이 있으면 대상 문단 하나의 단일 컨트롤만 허용한다. 복제한 모델의 감추기 컨트롤을 소유 증명에서만 제외하며, 증명에는 재열기 직후 실제 페이지 분할을 사용한다.

래퍼 토큰은 문서 인스턴스와 직렬화 상태, 대상 쪽과 플래그를 고정한다. 적용 전 토큰을 재확인하고 적용 후 재열기, 본문 페이지 레이아웃, 비대상 문단과 구역 및 리소스 속성을 비교한다. 검증 실패는 체크포인트로 원복한다.

Windows 격리 프로필에서 오프라인 캐시로 래퍼 테스트 실행 파일을 빌드한 뒤 다음을 실행했다.

    build/rhwp-wrap/a041-port/wrapper.exe page_hide_flags_reopen_update_and_rollback full_body_page_deletion_engine_probe --nocapture --test-threads=1

2건 통과, 실패 0건. A041은 잘못된 쪽, 다른 문서, 오래된 토큰, 중복 컨트롤 거절과 설정·재열기·기존 플래그 유지·단일 체크포인트 복원을 검사했다. final.log SHA-256 0ed2e308c73ae4ebf0d3cec441872ef2629e60e7130cd39267de8b0f6a8c17bd.

앱 DocumentVersion 및 사용자 Undo 스택, UI·Agent 연결, HWP, 첫·마지막 쪽, 다른 쪽에 감추기 컨트롤이 있는 문서 및 복합 문서는 후속 범위다.
