# NR-26 네 번째 Windows 통합 검수

기준 9a171babd. 18946c922, 90edd58a5, 9bf504617을 지정 순서로 충돌 없이 적용했다. 후보 21076b0d02ae2a23d913869c1b4dc512a03d797b, 트리 81f4d9e182b9074b0dbdbcf7112d954907499b64, 전체 추적 소스 아카이브 SHA-256 eb8f33b4cadf364c7c0f839932611b74684fce45f37a1b874a2dbe2236d1c031.

Windows GNU Rust/Cargo 1.93.1. 준비 엔진 2d33cc40da36477e 256개 패치의 SHA를 후보에 대조했다. 준비 매니페스트 2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 첫 배치 7641811bb의 자체 오프라인 레지스트리와 타입 캐시를 재사용했다.

| 검사 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| 일반 앱 타입 검사 | 종료 0 | 2fd694574f8ae30c73bb3687010cd0a06e7ce5c376b2d229905b6ebbae33965a |
| 격리 Win32·루프백 타입 검사 | 종료 0 | e0f44ab0e993f0f15b6a9e4247cb3514e71381d3e6892fe0b881ba929d5c2445 |
| 정적 메뉴 ID | 293개 고유, 1656·1819·1850·1851 등록과 디스패치 일치 | 3c1edce898426cd68e711759ce6b1084656f7ce7dec7f0df81859365c39af300 |

타입 검사는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native에 일반 또는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 적용했다. 3d9665aef 패키지 완료 신호 이후 격리 앱 단일 링크를 준비했다. 공통 소스 파일 목록 SHA-256 19b7953519a9ac4bb53738f6fb87ca8cb098c509af25a3400ce12448a1c5689e.

## 고정 후보 HWND

| 표적 | 결과 | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- | --- |
| native_local_linked_open_reference_sends_only_the_approved_dirty_revision | PASS | 88422d9835d3538bee8436f5933de75347d88075cc9edc054f46d7ceaf87939f | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_local_model_menu_sends_only_after_review_and_leaves_document_intact | PASS | cd4498225e3a623a13230c43d77eb7dd9a28c656929a6465bb09d512e5c4bb53 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_a005_rectangle_merge | PASS | 742e4f59d919bc586295448028641c552f6cb1102da1acee913c2e8b7ca71732 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_password_copy_menu_preserves_source_and_dirty_revision | PASS | e670337e48daea0e7f6c774490047ef108edd53977affa1bfd02f4a4d0fa4b60 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_openai_n007_append_title_xml | PASS | 1c84e94d813932e67b8c9cd4cf6c9548d60720fd396145ab488b0cce7cd4f7ca | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |

합계 5 통과, 0 실패, 0 미실행. 시험 EXE SHA-256 05347ed231368fb652c910d447604554ea02e079c82951c420a2b9ca33926ef2, 래퍼 rlib SHA-256 67ee25b88776bffa24a219a0cf668d315815bce8c9959c19f4078eab8127640a. 메모리·경쟁 프로세스 게이트 로그 SHA-256 56621d4eb6d08f77a0bd9744d0b2be1f711e5947c7e294352e7490316711ab43. 원시 소스·명령·로그는 전용 작업트리 build/nr26/21076b0d0에 있다. 사용자 프로필, 실제 IME, 정규 설치, 외부 전송·실계정·물리 장치는 이 범위 밖이다.

후보의 단일 링크는 물리 4.54GiB, Windows 커밋 여유 30.76GiB, 경쟁 컴파일러 0개에서 opt-level=0, debuginfo=0, 링커 단일 스레드로 시작했고 종료 0이었다. 각 표적은 고유 폐기 TEMP/TMP/APPDATA/LOCALAPPDATA와 기존 격리 데스크톱 하니스에서 --exact로 개별 실행했다. 모델 요청은 합성 localhost 응답을 사용했다.

R07 열린 연결 자료는 형식별 독립 UI 스레드에서 HWP와 HWPX의 승인된 dirty 인용, 업무 전환 및 늦은 편집의 전송 거절과 원본 보존을 검증했다. 세 번째 후보에서 발생했던 모달 단계 0 실패는 이 후보에서 재현되지 않았다. 단순 로컬 채팅 기준과 A005 실제 사각 셀 병합 승인 메뉴도 통과했다. A005 결과는 N029 전체 비교 UI를 포함하지 않는다. HWPX의 1851 독립 보호 사본과 1850 반복 제목 경계 삽입 역시 통과했다. #12 구역 간 선택과 #03 일반화 커밋은 이번 후보에 적용하지 않았다.
