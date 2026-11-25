# NR-13·21 A042 구역 기본 탭 내부 승인

기준 a702a5b93368fc6cf1f5126c3ec8a5a22bee4b24, 공식 준비 엔진 2d33cc40da36477e의 패치 해시 256/256 검증. 내부 승인 모듈은 파일에 연결된 일반 본문 구역 하나의 기본 탭 간격을 대상으로 한다. 현재 편집기, 문서·리비전, 구역, 원래 간격, 파일 경로와 지문을 결속한다. 승인 포트는 실제 본문 선택에서 읽은 현재 구역을 입력으로 받는다. 검토창용 문구에는 구역 번호와 기존·제안 HWPUNIT 값이 들어가며, 취소하면 적용 객체가 만들어지지 않는다.

적용은 현재 대상과 원본을 다시 검증하고 기존 구역 탭 포트로 같은 형식 임시 사본을 편집한다. 사본의 저장·재열기 후 페이지 배치와 전체 구역 간격을 대조한 뒤 실제 문서에 한 번 적용한다. 실사용 메뉴, 외부 모델, wire 연결은 후속 범위다.

Windows GNU 표적 재현은 동일 오프라인 캐시의 cargo test --release --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --test native_r10_context_boundary -- a042_section_tabs_approval --nocapture --test-threads=1 이다. 검증은 기존 R10 합성 인용 fixture에 누락된 source_identity를 채운 별도 사본 8e1d0f3a8cc4f44b74f42a7e345de31839a0066a에서 실행했다. 이 후보는 A042 변경만 포함하므로 기준에서 다시 실행하려면 R10 fixture 보정이 필요하다. 로그는 build/rhwp-wrap/a041-a3f2de1a/a042-approval-r10.log에 있다.

A042 양형식 표적 1/1 및 같은 실행 파일의 r10_context_permission_and_review_lifetime 표적 1/1 통과. A042는 취소, 값·구역 범위, 편집기·구역·리비전 변경, 외부 원본 변경 거절을 확인했다. 승인 시 6500 HWPUNIT, 명시 사용자 탭과 이웃 구역 보존, 같은 형식 디스크 사본 재열기, 원본 바이트 및 한 Undo를 검증했다. 링크는 가용 6,455,608 KiB에서 재시작했다. 전체 R10과 Win32 모달은 이번 범위에서 재실행하지 않았다.
