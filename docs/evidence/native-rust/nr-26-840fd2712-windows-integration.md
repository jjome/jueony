# NR-26 840fd2712 Windows 통합 검수

제품 840fd2712e21cbc07888c6203e1e0a773369003a, 트리 af10e4e85c18f7576c12d36333debab9bbc8c252, 소스 아카이브 SHA-256 e338ff7421bae0ff905fcd44a06605004336031f40b621703fcd07e80ba03504. Windows GNU Rust/Cargo 1.93.1, 엔진 2d33cc40da36477e(256패치, 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539), 잠긴 오프라인 캐시를 사용했다. 공통 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 구성 | 종료 | 로그 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | 992f770e906d9e8751d275c30dac6934cc911e7c713a0b1a5429a88349c9d2f6 |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | 87632d6fea7d1a9c83f4e39d8bb078953ee817d9393272c0fad66111963592fe |
| --test native_r10_context_boundary | 0 | fc01d5ea08242b1972b805dba8622ac4f5ae0202619aca7f702f2db699de813b |

메뉴 ID 263개가 고유했다. 메뉴 로그 SHA-256 b6e2d9b50e55dc0bd523f5a304500a47de003cdc76ef5b40765ac729ebeac3f7. Win32 메뉴 디코딩 시험도 통과했다.

| 작은 하니스 | 통과 | 로그 SHA-256 |
| --- | ---: | --- |
| R10 | 71 | 9aa901cb337dbda8e628e6c9034928dc1d956a6dc711b0f9a3f5898a7ba98d24 |
| 로컬 행·열 매크로 | 3 | f33f0252fa4b6c6228bd5c5099b18b3aeb0d5e9cfe8afbd909269daa2812adb7 |
| CLI 및 G125 오른쪽 캡션 기하 | 12 | 59213cbe0a29c768b25acc4e1b09f0edc6255f1541a5d734ff9933ae52a5b63d |
| G132 직접 포트 | 2 | fb4d9f82c9756d09d02bfd69020628d76e1c4b3dbb9d87d1987c6b6c772164b5 |
| G114 래퍼 | 3 | 13971f3c2b8cee100d61af453467963b46fbe52b8c9f0bacbd89cfe9ddb99626 |

동일 소스와 두 기능 플래그로 시험 앱 한 개를 링크했다. 단일 링크 프로세스와 --threads=1을 사용했다. 다음 표적은 각 폐기 TEMP/AppData와 필요한 경우 비활성 데스크톱에서 각각 1건 통과, 종료 0이었다. 프로세스 재시작용 자식 실행은 한 번만 집계했다.

| 앱 시험 표적 | stdout SHA-256 |
| --- | --- |
| G132 HWP 원복·HWPX 편집 및 소유 경계 | 597ac0677f7eaac0fb4e0b8353a90b6d729f8d807c6c3c26e47cb8e27b3060d9 |
| G042 양형식 행→열·열→행 | 4353547eae908500e4cc132244743a6d3f834f2ae244a86b37b4f2e21496bbc0 |
| G042 열만 균등과 기존 행 보존 | bb00a084183b222f47202ac177e31af374fb834edfcebbe0f19659cdd9e1a0b2 |
| G114 공유 Cut 메뉴·키와 3×3 부분 선택 거절 | 97438b4ee609c1ba5d18b182ea05cbafc7bc8b45ad978ab96fe383378c2d7893 |
| G088 용지 기록 원복 및 동일 레시피 | 3a8dfcb8abd176c8d81deefc0cbfacaaa01be535c55cc6f21cb0487191b4138e |
| G088 배경 기록 원복 및 동일 레시피 | 512b9567e886ac9ce6a82f316373b017c06063efd0ea009de7547bae5c75b388 |
| G125 오른쪽 캡션 경고·표시 위치 | 188ed339c72170bf3fd50c49e3cda39bc203471c0539a3138cb73128edb74682 |
| N035 혼합 검색 재시작·선택 원본 | 0e0b176e5affbc8d7bbe119d8591076081f084909e0d401caea534f79afeb350 |
| N035 읽기 전용 프로필 재시작 | 118da26c38c83243566ea3c57b3db944d4d4ad8d341cdee7c206c6f94d028f1a |
| N035 지연 작업자 게시 거절 | 4cf558ab78299c6b866961ccfb7faa7f359eb6cce5e1ec99db518dfa45744730 |
| Win32 메뉴 디코딩 | 47edc4452245da1cdaa18bd81fc219ccf624cce68d147a07629bf62150d75f6e |

총 102건 통과, 실패·무시 0건이다. EXE SHA-256은 R10 096ee4f348be86ce655058a9bca03d4f353516f3824e75d9b71648bd2b1c5f74, CLI 905a7fb64456e7e3f704f1fbf1504a31d2b6006767b682cd73a5ced9bac8dc02, 격리 앱 c46c411cf7ddf6d4521966ddeb0810abdc1db40d9edb46e3f2bc7fb140ff2a60다.

G132 HWP는 부모 캡션 유무 두 시료의 병합·분할에서 재열기 조판 차이가 생기는 편집을 거절하고 원본과 이력을 원복했다. HWPX는 편집 뒤 같은 형식의 위치·Undo/Redo를 유지했다. G114는 합성 클립보드 경계이며 HWPX 제거는 지원 밖이다. N035는 테스트 앱 프로세스의 검색 재구축과 지연 결과 경계까지 확인했으며 디렉터리 알림 실험 및 설치본 재시작은 미실행이다.

CLI의 PDF 구조·원본 보호를 실행했다. 제품의 이모지와 다음 한글 겹침은 기존 미해결 상태이며 시각 재측정은 하지 않았다. 별도 Print SVG 폭 보정 실험의 결과는 이번 집계에 포함하지 않았다. D2Coding 폴백 경고는 CLI 로그에 남아 있다. 정규 릴리스 링크·설치, 시스템 클립보드, 실제 계정·프로필·장치 및 한글 2024는 미실행이다.

명령·지문 및 원시 stdout/stderr는 build/task17/840fd2712의 check-*와 r10-run-fresh/approved-hwnd 등에 있다. run-with-local-cache.ps1, build-r10.ps1, run-cli-wrapper-targets.ps1, build-isolated-app.ps1, run-approved-hwnd.ps1을 사용했다.
