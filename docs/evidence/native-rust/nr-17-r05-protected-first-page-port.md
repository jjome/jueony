# NR-17 R05 · 보호 문서 첫 쪽 화면 포트

기준 5ba3e9efb995a4ed16b3f892270601eea11a766f. 기존 ProtectedFileReadSession의 preview_first_page는 호출 시 암호를 받으며 파일 ID와 지문을 확인한 뒤 고정 엔진으로 재인증한다. 기존 화면 레이아웃의 첫 페이지를 투영하고, 복호화 코어와 암호를 세션에 보관하지 않는다. 네이티브 공개 결과는 ProtectedFirstPage이며 수평 텍스트 런을 비공개로 보관한다. DocumentVersion, 본문 접근자, 평문 저장·업무·복구·AI·PDF·클립보드 출력은 제공하지 않는다.

paint는 현재 프로세스와 UI 스레드가 소유한 HWND의 화면 DC만 사용한다. 먼저 클라이언트 영역을 지우고 원본 파일을 다시 검증한 핸들을 그리는 동안 유지한다. 단계 중 파일이 바뀌면 이전 텍스트를 표시하지 않는다. 초기 범위는 수평 텍스트와 기존 런 좌표를 사용하는 전용 미리보기 표면이다. 글꼴 동치, 그림·도형·세로쓰기 등 전체 조판은 미검증이며 이 포트에 포함하지 않는다. 고정 빌드에 native-skia가 없으므로 Skia PNG 기능이나 PDF 경유 대신 기존 레이아웃과 Win32 화면 그리기를 선택했다. Window/메뉴 연결과 실제 소유 HWND 픽셀 검증은 후속이다.

Windows GNU 소형 래퍼 표적 rhwp::password_protected_copies_reopen_with_their_structure_intact 1건 통과. 합성 HWP·HWPX 모두 인증된 첫 쪽에서 기대 본문 런을 확인했다. Windows 기반 라이브러리와 native_file_flow의 메타데이터 검사 종료 0. 파일 흐름에 잘못된 암호, 다른 파일 ID, 유효하지 않은 HWND 거절을 추가했으며 이 새 파일 흐름과 실제 GDI 창 그리기는 실행하지 않았다. 정규 앱 링크 없음.

build/r05-protected-page의 wrapper.ps1, type.ps1로 재현한다. wrapper.log SHA-256 5d46c954af0dae47c84ee770d411985b74efe0553d21077b2556a1013b43b8a0. type.log SHA-256 d8a4b87108f7766649f31739c0e978d12ff28b4517525cd727630d705f1f8b9a.

## Win32 Open 연결

암호 입력 창의 기본 선택은 기존 문서 정보다. 사용자가 첫 쪽 텍스트 미리보기를 체크한 경우에만 선택 capability에서 한 번 복호화해 가로 텍스트를 투영한다. 입력 버퍼는 미리보기 창을 띄우기 전에 폐기한다. 미리보기는 편집기 소유 모달의 빈 Static 자식에 그린다. 텍스트를 컨트롤 값에 설정하지 않으며 편집 탭·TSF·클립보드·PDF·업무 복구·AI 포트를 호출하지 않는다. 화면이 다시 그려질 때 파일 ID와 지문을 확인한다. 교체가 확인되면 표면을 지우고 닫은 뒤 기존 파일 변경 안내를 표시한다.

두 정확 HWND 필터는 각각 기존 격리 테스트 소유 자식 프로세스에서 실행한다.

- window::window_tabs_test::window_protected_open_test::native_protected_first_page_hwp
- window::window_tabs_test::window_protected_open_test::native_protected_first_page_hwpx

실제 소유 모달의 title/class와 Static 표면, GDI가 성공적으로 그린 런 수가 0보다 큰지 확인하도록 작성했다. 일반 닫기와 미리보기 중 동일 바이트 다른 파일 ID로 교체 후 강제 재그리기를 검수하며, 해당 실패에서 그리기 영수증이 0으로 초기화되고 원본 및 현재 탭·Undo·복구 기록이 유지되는지 검사한다. 합성 암호와 본문은 로그에 출력하지 않는다.
Windows GNU 메타데이터 검사에서 래퍼, 편집기 라이브러리, Win32 시험 구성 및 파일 흐름 종료 0. build/r05-protected-page-ui/type.ps1 -Metadata, type.log SHA-256 f964fe0f1638c1a82af737c0981d0fc47ae038b431556ec81d1cf8c69e555cff. 새 GUI 링크나 HWND 실행은 하지 않았다.
