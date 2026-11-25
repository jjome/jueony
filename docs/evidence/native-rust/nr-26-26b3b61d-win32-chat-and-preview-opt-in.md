# NR-26 정규 Windows 스위트 기본 제외 2개

로컬 main 점검 기준 `42f5365c7cbb4d15c035a3ffe1e329ac82064b6a`, 제품 기준 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. 작업 01의 `validation-26b3b61d/source.log` 및 `test.log`를 대조했다. 후자의 SHA-256은 `7e22a0b94d212f77ea464f39282ad1a460480ac7d4d6f0a4cdc846cc0b1137f7`이다. 기록된 기존 `package-27e4b1bc/target/x86_64-pc-windows-gnu/release/deps/jueony_editor_native-a818401e3ff8384b.exe`의 실제 SHA-256 `d240dbbb35abe4c02032686d3b26ad66962c273070f7e00b13eb149a87d0b76c`가 두 실행 전후 유지됐다.

각 검사에 별도 새 스크래치를 만들고 프로세스 전용 TEMP·TMP·USERPROFILE·APPDATA·LOCALAPPDATA를 지정했다. `JUEONY_G127_PREVIEW_DIR`와 `JUEONY_PRINT_PREVIEW_SMOKE_CHILD`가 없는 상태에서 하니스를 시작했다. 미리보기 하니스가 자체 자식 프로세스를 시작했으며 내장 합성 PDF 경로를 사용했다.

| 테스트 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| `model_dialog::chat_model_win32_test::chat_record_win32_model_selection_and_stale_review` | 1건 통과, 실패 0, 종료 0, 0.28초 | `opt-in-chat/run.log` · `8ad5fa3550d66d31948116fb0b7bcfe4d5aaa5a75c96e386dc5e42d347bc2d34` |
| `print_preview::tests::owned_preview_navigates_a_real_two_page_pdf` | 1건 통과, 실패 0, 종료 0, 부모 0.41초·자식 0.35초 | `opt-in-preview/run.log` · `f2b9536044558310a5e59d7de6ce287dcad6091379ced32a884917018048784a` |

채팅 테스트는 채팅별 모델 설정, 합성 응답 및 업무 리비전 변경 후 오래된 승인의 거절을 확인했다. 소스의 `DummyProvider`와 메모리의 합성 값만 사용했다. 미리보기 테스트는 내장 색상 PDF의 두 쪽 이동과 1·2·4쪽 모아보기의 렌더와 순서를 확인했다. 로그는 작업 17의 `build/task17/26b3b61d/` 아래에 있다. 재현은 동일 하니스를 각 이름으로 `--exact <이름> --ignored --nocapture --test-threads=1`로 실행한다.

실제 모델 요청·운영 키, 사설 데스크톱 분기, 물리 인쇄 및 정규 설치 GUI는 미실행이다. 새 빌드·사용자 프로필·제품 코드·공용 main·진행 문서·원격 변경은 없었다.
