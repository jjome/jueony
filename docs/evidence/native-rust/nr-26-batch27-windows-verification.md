# NR-26 27차 Windows 통합 검수

로컬 main 96b9a1b55657a102d6a53de385e42b3a4cd88e22에 ed6b2fd21e0a02a4b0d23bacf787ab76237a1df8, 97d78c18e5eda9de7469743111f9cbd958498df8, c3372d7d8d543acebd4fb1d5f1596937a9cd1b9d를 순서대로 충돌 없이 적용했다. 고정 후보 5d3b7e9601142eb3dcb47f1e8e507f63c6f5568b, 트리 3a5dad68799f0d6f5581cbc772f44da915dd6ac9. git diff --check 통과. 공식 257패치 ccf528d99a449241, upstream 1a76570e833917d15817415a53c09ad61ab3203f, 매니페스트 SHA-256 51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390을 재사용했다. 공식 패치·준비 스크립트·Cargo.lock은 26차와 동일하고 메뉴 294개 중복 0이다.

잠긴 오프라인 Windows GNU 일반·격리 타입 검사, 단일 저메모리 격리 앱 링크와 --list 모두 종료 0. 링크 직전 물리 메모리 3,901,730,816바이트, 커밋 여유 32,311,459,840바이트, 경합 컴파일러 0개. 등록 849개 중 총 6개를 정확 모듈 이름으로 별도 합성 폐기 프로세스에서 실행해 모두 통과했다. 실패·미등록·시간 초과 0이다.

| 실제 HWND | 결과 |
| --- | --- |
| n023_narrow_dpi_releases_hidden_chat_splitter_capture | 통과 |
| native_openai_n005_hwp_3x3 | 통과 |
| native_openai_n005_hwp_3x2 | 통과 |
| native_openai_n005_hwp_2x3 | 통과 |
| native_chat_pane_width_keyboard_mouse_and_restart | 통과 |
| g111_tab_close_does_not_publish_zoom_after_a_workspace_switch | 통과 |

R12/N023은 업무 트리 역할, 구분선 MSAA 이름과 버튼 역할, F6의 Win32 포커스, 96/144/192 DPI에서 실제 격리 HWND 구분선 마우스 캡처 및 좁힐 때 해제, 문서 포커스 복귀와 폭 설정 보존을 모두 확인했다. 각 DPI 로그의 MSAA Focused 비트는 구분선과 트리 모두 false로 관찰됐다. 이 비트는 격리 데스크톱의 진단값이며 일반 데스크톱이나 실제 보조기기의 보고값은 미실행이다. HWP 3×3과 대조 3×2·2×3은 합성 표·localhost 시험에서 모두 통과했다.

26차 보존 608개와 방향 확대 영수증·로그·EXE 및 시료를 포함한 709개 항목, 27차 읽기 전용 합성 시료 네 파일의 전후 SHA-256이 모두 일치했다.

| build/nr26/batch27 산출물 | SHA-256 |
| --- | --- |
| product.tar | 517d370226e3abbc8d069b196c117e85b96b2f5b16f51e803b3f0942b36e483c |
| isolated-app-tests.exe | 1b009e3a8569757303ba5f82b9c271284d6f70433439d27fdc800298886b3aa9 |
| type-regular.log | d8282972aeabdc35177b2c65c5041d86ea8474b8f9a37dfc65fa362db1d7ab9e |
| type-isolated.log | 0f342573c4d672ab7b20356932d42671f75db9518df6b79800da5f2ad152eded |
| cargo-test.jsonl | 0f2d08d45c9c1a58be092e619185949827ee587d32dde9d20ebf8588f3ceb984 |
| hwnd-driver.log | e4b12584808ca2c183251a583837263d8cd92536636671314f5163b836a39264 |
| test-list.log | 6f105c66012f562ffebe68379abd0d9cc09e6b8590a2df6bf2dc5a99fdc8eb54 |
| N023 stdout | 1a02b8bb370499c5f957c0c0e65b1a315b0826ec3ac8c2cb6846a8aa032298d7 |
| HWP 3×3 stdout | 5bc5e4030be3789bb18a470c4f8f372e5a0f2b43782821a8a6cc079db0d07639 |
| preserved-before / after.json | c0989d5253705a790728c3aa7cd747634e9e144bc25dae7eea1875303543b5ed |
| fixture-before / after.json | 04fb22cbc371d907e8f750a014b201c90e86998b9f3a774b66119a31b45799cf |

각주 UI와 합성 승인 이력 후보, 정규 설치, 한글 2024, 외부 모델·실계정과 물리 장치는 이번 검수 범위에서 미실행이다.
