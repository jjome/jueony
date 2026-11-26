# NR-26 열세 번째 Windows 통합 검수

기준 a11f959eb에 1d3087f2d, 1eea391f6, 4d2d87c76, 16969cb3a를 순서대로 적용했다. 후보 95722913a5c19979b0cd38a66eefc0957f734f8f, 트리 64d296b8736cf37ab50aaeeb850a91b5bea0ef28, 전체 추적 소스 아카이브 SHA-256 535e72abab4b0660936cf5256249c864410ed328314961703cef2bc11d7149ca.

Windows GNU Rust/Cargo 1.93.1. 준비 엔진 2d33cc40da36477e 256개 패치의 SHA를 후보에 대조했다. 준비 매니페스트 2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 첫 배치 7641811bb의 자체 오프라인 레지스트리와 타입 캐시를 재사용했다.

| 검사 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| 일반 앱 타입 검사 | 종료 0 | 92105ad176c234df16624161db2cabeb4ad9b1260fb4af349b927ed8b49438cd |
| 격리 Win32·루프백 타입 검사 | 종료 0 | ffb587e9e1891443cd16eeb724051eb7b2478686064197b1d347d50cc6acfdb5 |
| 정적 메뉴 ID | 293개 고유, 1031·1819·1849·1850·1851 등록과 디스패치 일치 | fad1c0377fdfee7486aaeeb55ceffa531e46e994f13f0a8ed230f502af3bde0a |

타입 검사는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native에 일반 또는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 적용했다. 격리 앱 단일 링크를 준비했다. 공통 소스 파일 목록 SHA-256 75bb7734134d8b17c020ea3861870dfc3c42cc46a405d4f216b5d42843e3a31e.

## 고정 후보 HWND

| 표적 | 결과 | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- | --- |
| native_protected_selected_page_hwp | PASS | 78913bc4434d390360f5affa47367588379196351b2ef864a299f882e7738245 | 0fe8d66e069627cae54dad536ca72dfb1a08cc4f77248582e86096741019d033 |
| native_protected_selected_page_hwpx | PASS | 9595b11e8d05cf07a1903b5104b18af10644efb913fd0e49c17e4e9e7399edd5 | 0fe8d66e069627cae54dad536ca72dfb1a08cc4f77248582e86096741019d033 |
| native_protected_first_page_hwp | PASS | 1c51a7fc29a35687cdca24f957f61a5bb474a3e029e66a20491590bd1d2e7065 | 890ff0042b0328a78991f73d67a4becb0522a38b6e55fa0845b352f73cb46c5d |
| native_protected_first_page_hwpx | PASS | 654fe3c8fa2637ba5f83c0ba0149c3eff24a4a5daa82b2fcac5feebd7eb15d4d | 890ff0042b0328a78991f73d67a4becb0522a38b6e55fa0845b352f73cb46c5d |
| native_protected_open_menu_hwp | PASS | e023e02ef54fb4548a41189b98e2134dea63bc0235b209b2d34b2d80e7980154 | 859ccef784f10ec7acf277f9a87c5335040974442a033f848d448c1680377c10 |
| native_openai_n007_append_title_binary | PASS | 8ae58be8add6af2126d62f4ca5257268982944417b9e99d9648802bf0b2245fe | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_n007_append_title_xml | PASS | 50ae64b6ccedd0428c10ee067ca033bc3f76302eeb9f82d0f90c5f25a6884b4c | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_agent_candidate_activity_save_dialog | PASS | f9e48986b17eb29bb714c02b2e7b507eb9eb1e308dbd7a0f58f4603f21f07210 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_agent_candidate_menu_bounded_calls | PASS | a1ce2640bdf94075e3e0ffe3e1f34327e378601bd5de9d37643bddd48ef73e5c | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |

합계 9 통과, 0 실패, 0 미실행. 시험 EXE SHA-256 81f2a71b71ca1db489cbba4af26a1c432e5b21930b2739535bd1e52c294ab4f0, 래퍼 rlib SHA-256 4c99dd1c8b7b6e74fc2b9eb8e214a09254a4d3a655ba1541cccd9536b9d4a3ce. 메모리·경쟁 프로세스 게이트 로그 SHA-256 f15b286dcc0b64587c4d736c338e8518dafdb432d0dbbf267579b8408fb707c1. 원시 소스·명령·로그는 전용 작업트리 build/nr26/95722913a에 있다. 사용자 프로필, 실제 IME, 정규 설치, 외부 전송·실계정·물리 장치는 이 범위 밖이다.

#05 별도 257패치 래퍼의 첫 빌드·실행 종료를 확인한 뒤 대기했다. 타입 검사와 앱 링크 모두 경쟁 컴파일러가 없는 시점에 시작했다. 이 후보는 고정 256패치로 유지했다. 링크 시작 물리 4.21GiB, Windows 커밋 여유 30.61GiB에서 opt-level=0, debuginfo=0, 단일 링커 스레드로 시험 앱 하나를 링크했다.

--list에서 완전한 모듈 이름을 확인했고 각 --exact의 최상위 한 건 통과를 대조했다. 보호 문서의 선택한 쪽(둘째 쪽)과 첫 쪽이 HWP·HWPX에서 각각 통과했고 기존 HWP 보호 Open도 통과했다. N007 1850의 양형식 stdout에 새 apply-heading-span 시나리오의 동형식 재열기와 한 번 Undo/Redo 및 passed를 확인했다. 기존 확장 표 apply-expanded도 두 형식에서 통과했다. G086의 별도 활동 저장 대화상자와 후보 호출 제한이 통과했다. 폐기 프로필과 합성 localhost만 사용했다.
