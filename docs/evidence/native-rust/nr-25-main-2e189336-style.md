# NR-25 2e189336 설치 스타일 진단

기준은 2e189336e6ca23a8ab79fd7e76d8a278a1331755다. 고정 Windows GNU 도구와 worktree 캐시로 cargo build --locked --offline --release를 실행해 4분 3초에 완료했다. build/nr25/main-2e189336/kit의 앱 매니페스트 SHA-256은 f538575ceed0094ade7da2c1fc6874010d53411ac08a31b7296fb0d89c8d4a62다. [빌드 영수증](nr-25-2e189336/verification-editor-build.json)

Test-InstalledLayoutAndMacroMenus.ps1에 -BuildRun build/nr25/main-2e189336 -ScratchDirectory <새 폴더> -LayoutFixture build/nr25/main-837175fd/import-retry/docx.hwpx를 지정했다. -StyleOnly에서 실제 메뉴 ID 1515가 활성화됐고 편집 HWND가 활성 및 포커스 HWND였다. 합성 마우스 드래그 동안 편집기 캡처가 0건이었고 스타일 창이 열리지 않았다. 합성 입력과 스타일 검수 사본의 SHA-256은 EA3464AF3D6030AB9144862ECDFAD258A5A08E95C42F63881E578C5FE74D9844로 일치했다. 기본 실행에서 2단→1단 저장, 셀·구역 매크로 취소, 원본과 설치 파일 보존이 통과했다. [스타일 로그](nr-25-2e189336/gui-0.txt) · [설치 회귀](nr-25-2e189336/gui-1.txt)

동일 소스에서 cargo test --locked --offline --release --features native-isolated-desktop-tests --bin jueony-editor-native body_style_creation_dialog로 빌드했다. 초기 실행은 격리 데스크톱 생성에서 0x80070005를 반환했다. 격리 데스크톱 생성 권한을 부여받은 뒤, worktree TEMP/TMP와 같은 실행 파일로 표적 한 건을 실행해 통과했다. 하니스는 키보드 선택 범위가 비어 있지 않은지 먼저 대조하고 ID 1515에서 이름 입력, 적용, 서식과 Undo를 확인한다. 설치 증거와 비교하면 실패는 메뉴 등록이나 포커스 부재보다 앞선 유효한 선택을 만드는 자동화 경로에 있다. 좌표 히트 실패와 마우스 캡처 거절은 이번 증거로 더 구분할 수 없다. [격리 데스크톱 하니스](nr-25-2e189336/style-harness-desktop.txt)

설치본의 스타일 생성·저장은 여전히 미확인이다. 실제 사용자 프로필이나 TCP 정책은 변경하지 않았다.
