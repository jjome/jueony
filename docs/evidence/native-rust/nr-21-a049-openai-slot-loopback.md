# A049 OpenAI 다음 표 붙이기 제안

기준 1dc5f9e9. 편집 메뉴가 아닌 모델 메뉴의 ID 1798을 사용한다. 앱은 현재 HWPX 표와 바로 다음 호환 표 한 쌍만 지역 후보로 봉인한다. 기존 OpenAI gpt-4.1-mini 모델 선택, 전송 확인과 N045 정책을 재사용하고 응답 승인과 실제 편집은 기존 Agent 검토 대기열로 분리한다. 전송 문구는 고정이며 실제 표의 텍스트, 셀 주소와 좌표는 직렬화하지 않는다. 도구는 strict 단일 slot=0과 추가 필드 금지다.

공식 준비 소스 14adbbf83c779371, 255패치, 매니페스트 SHA-256 6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23의 기존 정식 Cargo release 캐시 엔진을 링크했다. Rust 1.93.1 GNU 오프라인으로 build/rhwp-wrap/g098/build-a049-provider-pinned.ps1 실행. 첫 분리 rlib 시도는 전이 의존성을 찾지 못해 같은 공식 캐시의 release/deps/librhwp.rlib로 전환했다.

a049-provider.exe native_openai_a049_join_release_menu native_a049_menu document_menu::tests --test-threads=1 --nocapture 3건 통과(a049-provider-final.log). 폐기용 프로필·키·합성 HWPX를 사용했다. 실제 격리 HWND에서 전송 거절, N045 차단, 루프백의 고정 문구·스키마, 중복 호출·좌표 인수 거절, 편집 취소, 셀 변경, 승인 후 탭 및 리비전 변경, 정상 붙이기와 HWPX 재열기·한 번 Undo 및 원본 바이트를 확인했다. 일반 수동 메뉴와 전역 메뉴 ID 검사도 통과했다. 실제 외부 계정/서비스와 한컴은 미실행이다.
