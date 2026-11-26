# G019 탭 전환 후 TSF 선택 소유

기준 9742ce727d5e4d9b1bddaf76f2a86d8f37e3b523. 기존 합성 HWND 테스트는 동등한 로컬 문서 버전을 가진 탭의 종료된 조합을 전환 전에 반영하고 늦은 메시지를 목적 탭에 적용하지 않는지 검사한다. 기존 셀 전환과 승인 보류도 독립 표적을 갖는다. 이번에는 목적 탭의 한글·보조 평면 혼합 문자열에서 역선택을 만들고, 원본 탭의 지연된 TSF 메시지 뒤에도 ACP 시작·끝 및 활성 끝이 유지되는지 단언했다. 다문단 혼합 Unicode와 실제 IME는 이 표적 범위 밖이다.

제품 변경 없음. rustfmt 구문 검사 도구 경로 미확인으로 미실행. 새 Win32 링크·실행은 미실행이다. 실행 표적은 g019_tab_switch_drains_source_commit_and_late_updates_cannot_cross_documents다. 이 기준에서 제품 결함은 실측하지 않았다.

후속 격리 앱 타입 검사 통과(종료 0). 작업 17의 8b7a97843 소스 아카이브를 독립 사본에 풀고 후보의 window_g019_test.rs만 복사했다. 해당 캐시의 isolated-app-command.json, 격리 앱 라이브러리 rlib 및 extern 의존성을 읽기 전용 재사용했다. Windows GNU Rust 1.93.1, native-isolated-desktop-tests와 model-loopback-tests, rustc --test --emit=metadata를 사용했다. 링크·실행은 하지 않았다. 정확 실행 필터는 window::g019_test::g019_tab_switch_drains_source_commit_and_late_updates_cannot_cross_documents이며, 로그는 build/g019-type/check.log다.
