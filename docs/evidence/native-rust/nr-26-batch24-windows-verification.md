# NR-26 24차 Windows 통합 검수

로컬 main 420ad97d0056b93cc9431508890560b0f4ee3ded에 dbd2c1bce, 3b7cea309, 8d792dddb, e2bc5b38b를 순서대로 적용한 준비본은 9b8fafc36b5441452ca7801aada4f0b47901f0af다. 별도 ref에서 a6e66f806160c1b30dc5ef855d82782b6ad73209와 9cc413443abc75eef84eeb6c9fe7e7e78d5474a8을 추가했다. 충돌 없이 고정한 실행 후보 7bf809780a260057fc46e24b573e7644030e098b, 트리 2bbbcc188373735cc5dc0b64153fb2115e9e4d05. DOCX 389f035f531955d58ee9032127219a3af07219c1은 기준에 이미 포함됐다. git diff --check 통과.

공식 257패치 ccf528d99a449241, upstream 1a76570e833917d15817415a53c09ad61ab3203f, 매니페스트 SHA-256 51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390을 대조했다. 준비와 완성 후보의 메뉴 선언이 같다. MenuCommand ID 294개 중복 0, 1852는 ParagraphStyleAlignment다. 이전 23차의 309개 영수증 및 원시 결과·EXE·시료를 포함해 최종 378개를 해시 기준에 포함했다. 읽기 전용 합성 머리말·본문 HWP/HWPX 네 파일도 23차 원래 해시를 대조했다.

Windows GNU cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native와 격리 구성 --tests --features native-isolated-desktop-tests,model-loopback-tests 모두 종료 0. 일관 257 Cargo 그래프, 엔진·래퍼·앱 opt-level 0, debug 0, LTO 비활성, 링커 단일 스레드로 격리 앱 한 번 링크하고 --list를 확인했다. 링크 직전 가용 물리 4,526,592,000바이트, 커밋 여유 32,562,241,536바이트, 경합 컴파일러 0. HWND 게이트에서 다른 격리 앱 0개였다.

등록 846개에서 정확 표적 7개를 각각 별도 폐기 프로세스에 --exact --include-ignored --test-threads=1로 실행했다. 통과 6, 실패 1, 미등록·시간 초과 0. G039 머리말 HWP/HWPX는 둘 다 실제 1852 요청의 비교, 취소, 교차 탭·늦은 리비전 거절, 정렬 적용, 한 번 Undo/Redo, SaveAs와 동형식 재열기, 직접 굵기와 원본 보존을 통과했다. 기존 본문 두 형식, DOCX Shell 선택·승인·파일 보호, 비동기 참고 갱신·취소 후 비발송도 통과했다.

N023 최초 실패는 window_chat_pane.rs:846:59의 호출 state.chat_pane.controls.get().unwrap()에서 None, 종료 101이다. 실제 채팅 패널 메뉴 호출 직후이며 DPI 루프 이전이다. 왜 컨트롤이 생성되지 않았는지 현재 로그에 상태줄이 없어서 확정하지 못했다. 96/144/192 DPI의 좁은 창 숨은 구분선 캡처 해제, 가운데 포커스, 폭 설정 보존은 미도달이다.

같은 Cargo 프로필의 정식 native_docx_table_copy에서 두 개를 별도 실행했다. 확장된 explicit_single_decimal_label_reopens_as_text_and_override_falls_back는 정상 연속 7·8, 경계 폴백, 승인 해시와 기존 대상 보호를 포함해 1/1 통과. 기존 대조 text_only_docx_still_reopens_as_body_paragraphs도 1/1 통과. 389f035f5는 기존 한 시험 이름 아래 새 번호 시나리오를 펼쳐 등록했고 새 이름 두 개를 추가하지 않았다.

| build/nr26/batch24-final 산출물 | SHA-256 |
| --- | --- |
| product.tar | 67f02455219a8a367093b05fefdc2b1ddf01242a160f2c3250a205c621a9b8b7 |
| isolated-app-tests.exe | 1625a7dfd8b96682cb0a1513dde126a7d63ebe4f71c9f7ec0cd23f309292dcde |
| type-regular.log | cae4a73e637236f007485f02c634a2dd5df70fc9deae863ffca5091c48cca2c0 |
| type-isolated.log | 670f3d85458d809dcaa3789fa400a997bbd2739b3acb39158554180ebdd5bf49 |
| cargo-test.jsonl | 8651bfbf36f362afe7fd5cba03918ed4765b0404632531b820f79c82d1a373a9 |
| hwnd-driver.log | 9063e7fe73c12bf7ab0ba4c2335e1294b6aa80f3c3efe5618b31b1da91ebaeff |
| test-list.log | 2f6c9653e92971dff46ce2b294b5c0742be3c4db60ee20cd60dcb825bcc69fb0 |
| N023 stderr | 950855548592dca48b6b38a222e0bd9154b677707f99299935962c5468c1d237 |
| optional-file.exe | 8082b038915a29a3d024a460448d544e29997caa2709b2ac059f447a4e576072 |
| DOCX 숫자 및 평문 로그 | fd70c97ebbc7742e0f7ad6e4659da303c94c905e484a578bf1d89659b29b79be / f324882c7b8ee9993123b4a8b189ff71237ff069efcd57248953a604b0b6f15e |
| fixture-before / after.json | 36b9f09ee39e86267f5b76455d6bcc351396fea12b27e9bb923bd800210b666f |
| preserved-before / after / after-optional.json | da030d3e546efd84583a176460bb96d13a0c67529504a7ce1992850222c103e6 |

보존 항목 378개와 합성 시료 네 파일의 실행 전후 지문이 모두 일치했다. 정규 설치, 한글 2024, 실제 계정·외부 모델과 물리 장치는 미실행이다.
