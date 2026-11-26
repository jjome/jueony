# NR-26 아홉 번째 Windows 통합 검수

기준 c852ebaed432ffd14804621959acb96a2fc77251. be578dd14, 8c29290ee, 36ee36fef, 77c5d81ca, 61f39c399, 0252d4c1f, 3a00fd257, b0b48f9e6, 120198b6c, af7cf26d7, 88e6104e4를 지정 순서로 충돌 없이 적용했다. 후보 038ab56c9b11f3596d46ad1a18c135a1c0df905f, 트리 d59d01ef09075f63e158096e3d4521a9e45e9a1a, 전체 추적 소스 아카이브 SHA-256 32f7515324efd8006f0583e8f53e5adf4da9453b07f65f15fb31babb497118a0.

Windows GNU Rust/Cargo 1.93.1. 준비 엔진 2d33cc40da36477e 256개 패치의 SHA를 후보에 대조했다. 준비 매니페스트 2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 첫 배치 7641811bb의 자체 오프라인 레지스트리와 타입 캐시를 재사용했다.

| 검사 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| 일반 앱 타입 검사 | 종료 0 | 46d98f60fc08a86082e599697115983458a71eb5278d0a1e67d7dfe000fd5618 |
| 격리 Win32·루프백 타입 검사 | 종료 0 | c09813fc17091a7163a7aaea996da563cfc6e8c8f20b4129ca331791188e8703 |
| 정적 메뉴 ID | 293개 고유, 1031·1819·1849·1850·1851 등록과 디스패치 일치 | fad1c0377fdfee7486aaeeb55ceffa531e46e994f13f0a8ed230f502af3bde0a |

타입 검사는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native에 일반 또는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 적용했다. 격리 앱 단일 링크를 준비했다. 공통 소스 파일 목록 SHA-256 deb98f37cf83a79e8e2c9a66e2b16140993c9bda89386a0a8b5ddf731dabf40b.

## 고정 후보 HWND

| 표적 | 결과 | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- | --- |
| native_openai_n005_hwp_3x1 | PASS | 77f42876364bdca76e405e2b66966ba32013f3df1acbb55b50219b65b2db9078 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_n010_month_fill_menu_uses_a_local_plan | PASS | 67bdd05ee2c4560a7dcfed7f962f48275a489185ccdf53426dc31cd812212ce2 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| n012_native_body_character_style_keeps_exact_stored_shape_and_undo | PASS | e8e3e9b187cbe87874a6d85967252d420a6b4abf8d4fa4e8d783ef9840de660b | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_local_open_reference_set_keeps_three_tied_sources_in_selection_order | PASS | 2318dddb1db9e710c94190d02340c393173c6f74722f47117e03748dd71fed0e | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_local_open_reference_pair_keeps_selected_source_through_approval | PASS | 6af4b50417d6b339a58a91017128d47af9d9864d893a6102df7e88c4e6b12357 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_reference_uses_only_the_approved_open_tab_excerpt | PASS | 8c134a7580ca5c53302c74560c8372971108519f5ad5fc308005c9e03040217a | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_protected_open_menu_hwp | FAIL (1) | f414de72871a44e65c95a9c2162a06482e0e3db1eb5aae4148c5da5b47d02a75 | e1cedcc45240416dc58e7f99728f63a160588bbec381f417fe338bf2a6a9ec4e |
| native_protected_open_menu_hwpx | FAIL (1) | 5b58f7c796135252497badc2a9a11589f84c90b56b05ded50576d79a63fc7ca1 | e1cedcc45240416dc58e7f99728f63a160588bbec381f417fe338bf2a6a9ec4e |
| native_agent_candidate_menu_bounded_calls | PASS | a305acc054ccbda34c2c4939f690d4544bc4fb32992501fc9c4158141368c7cf | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |

합계 7 통과, 2 실패, 0 미실행. 시험 EXE SHA-256 01806a9009bd64a98470613fe1fe5b25c7678cbcffbc0907caa6b29e10c0299c, 래퍼 rlib SHA-256 e069fa6fb9035e8d4e83ddd78b1c18dbe281465c7e3b0029bec09b016620afa0. 메모리·경쟁 프로세스 게이트 로그 SHA-256 ad256c01d99fe15da81972f6db5cd873456e344d8c896a1051b562f490eb1daa. 원시 소스·명령·로그는 전용 작업트리 build/nr26/038ab56c9에 있다. 사용자 프로필, 실제 IME, 정규 설치, 외부 전송·실계정·물리 장치는 이 범위 밖이다.

물리 4.41GiB, Windows 커밋 여유 30.73GiB, 경쟁 프로세스 0개에서 opt-level=0, debuginfo=0, 단일 링커 스레드로 격리 앱을 한 번 링크했다. --list의 전체 모듈 이름을 사용해 고유 폐기 프로필별로 한 건씩 실행했다. 보호 Open은 전용 격리 자식 모드에서 직접 정확 필터를 실행해 HWP 이름이 HWPX까지 선택하지 않게 했다.

N005는 수동 HWP 3×1 편집, 요청·편집 취소와 오래된 승인, Agent 적용을 모두 통과했다. 7차 타임아웃과 8차 수동 입력 거절은 재현되지 않았다. N010 로컬 월 채우기, N012 보존·Undo, 세 자료와 두 자료 승인, 공식 OpenAI 열린 탭 발췌 및 G086 후보 제한도 통과했다. G088 별도 파일 시험은 여기에서 실행하지 않았다.

보호 Open HWP/HWPX는 각각 한 건을 실행했고 하니스 자체의 20초 제한으로 종료 1이었다. 두 형식에서 Shell 반환 및 암호 취소·오입력 모달을 관측한 뒤 오류 메시지 단계에서 소유·클래스·제목이 일치했다. window_protected_open_test.rs:95의 메시지 컨트롤 검사에서 실패했다. 관측값만으로 암호 ID 114가 다른 컨트롤과 겹쳤는지 혹은 예상 확인 버튼을 찾지 못했는지는 구별할 수 없다. 본문 문구 비교는 그 검사 뒤에 있어 미도달이다. 올바른 암호로 여는 후속 경로는 미입증이다. 원시 stdout·stderr와 단계 관측을 보존했고 제품·하니스 소스를 별도 수정하지 않았다.
