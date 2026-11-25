# NR-26 bce642348 Windows 통합 검수

제품 bce64234814c2c6d2bb094d7b1fc86dfa8feaa89, 트리 a9b5ff7ba1bb2f3a694bca3d3f7e4d882272d005, 소스 아카이브 SHA-256 c04a993cfdc99572823356d937873aa1f8412105b6f654ac34ba10127c3a9adc. Windows GNU Rust/Cargo 1.93.1, 준비 엔진 2d33cc40da36477e(256패치, 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539)와 잠긴 오프라인 캐시를 사용했다. 지정 3316c2aa 릴리스 영수증을 관찰한 뒤 컴파일했다. 영수증 SHA-256 aaddcc67ce2471400c59961a901fc6085667783634e669a2933c2d4457d0bb6e. 검수 EXE는 bce642348에서 직접 만들었다.

공통 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 검사 | 종료 | 로그 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | 55d15c4720f8b1db815be9a21f4fafa4e407fffcc3bc286d209d6263cf02558e |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | 4226c58ee7d0f22dcd18b851bd5b155cf0127edeaf28be55f37a495786137586 |
| --test native_r10_context_boundary | 0 | b3824090a309d4613948aa7cb0edb818b55504b8e027aed28ab8277fb2a1013b |

메뉴 ID 263개에 중복이 없었다. 1818은 셀 배경 로컬 검토, 1819는 로컬 채팅 명령으로 이어진다. 메뉴 로그 SHA-256 b6e2d9b50e55dc0bd523f5a304500a47de003cdc76ef5b40765ac729ebeac3f7.

| 실행 | 통과 | stdout SHA-256 |
| --- | ---: | --- |
| R10 | 70 | d83b7053741a3bcd68de439dba40b46999b0aef948a6cfd8923478ba5854a463 |
| N038 로컬 행·열 | 3 | 88c2da51df80d3034c2aca932b86488661b1f52223e88ff587231656885a2412 |
| N011·문단 래퍼 | 4 | ee9a0a16c5b42de1a32b229154253e43a2819f715dfd74dcc6a14022062d6abb |
| CLI 검사·감사·PDF 포함 | 11 | 8722f305b1406c8610de04df388bf7f1fbc9d6ca128d81d9bcff63954f70472e |
| N038 별도 삭제 기록 | 1 | 6f48e38112a2bf46695c17b3c3a811ef3556823c6f6150a2bbf4564842bba935 |
| N003 불균등 격자 래퍼 | 1 | cb1b571bbc7ba6461669061289260e920c73f0a12a8ab2210df65d534935a4de |
| G114 조각·제거 진단 래퍼 | 2 | bddf5f991aed014a8f433dd1b3270ee21f220cedd802b0ba67acb12d62bc3eee |
| G046 HWP 여백 래퍼 | 1 | 9e5651ceed9b3420f2ff29eb8fe718cfd825ca4f34837de702cc2da2248cbf4e |

아래 격리 HWND 16표적은 각각 1건 통과, 종료 0이다. 각 실행은 폐기 TEMP/AppData와 비활성 데스크톱을 사용했다. 자식 재실행은 중복 집계하지 않았다.

| 실제 HWND 표적 | stdout SHA-256 |
| --- | --- |
| A033 셀 배경 | 7253bc0db1931b7125d967c424264377ca0b6cdaef54d85eb28e26c0740f6a67 |
| G046 HWP 여백 | d3277e602d67141d34be27e9561dbb0b157bc3ea2b97770947594bc33bd31ce0 |
| G120 중첩 승인 창 | 8ee094d14f4c2038eb164f186b50d9d34ba1b0e59f32460496d0251070652ff1 |
| G011 합성 발췌·낡은 원본과 역할 분리 | ce0f0bf06c5f91aed3427af79da07f1e85e5e9f87023326bc1dd8b524efd3353 |
| G122 표 계산·나중에 바뀐 원본 거절 | c0898e3ca41e272178d9c0df25bb5a41c3d92c2e0f40bcdd0d503415e0d5e782 |
| N008 수동 가로 병합 행 분할 | 9e262e28858b0639e208a71d77100bb961a71767829254c831f54da70d396de9 |
| N003 HWPX 세로 병합 셀 분할 | 236b515c3c2615b77db1a28842e7477fbef8b31fe9989a8d0f8040656d77a4ad |
| G114 합성 클립보드 조각·Undo | f445927ed087157e2a78ef9b4fd87364540a3bcca1df685b6a20cc2e4ed3a185 |
| N038 PNG 개체 | 52d0016ff2703cf11a3ca1102b5a6c97b21565adf98290d494da9417835ea09e |
| N038 사각형 한 축 | 9c0f1f79c35d831651e44852015a0b529228d7698433dbd50e385f9b9ce0be02 |
| N038 표 쪽 나눔 | fa83141b5d161327ba5df779b7815ab903e52deff691ed6d937707dc8bf191c1 |
| N038 제목행 반복 | 4e11efa44cc2558f1bff1132d4d7d59b8f61c7794a720cb349bd08ec1413284e |
| N038 셀 굵기 | ac2ae29b17cf409d92726dafb6f178d0a27dc8ee08a63874adb6637b5c6c968e |
| N011 점선 보호·글자 모양 전송 | cf51481f867d06286cd77738368fd7010f45789b074b9062d367085fdf6966e3 |
| G125 일반 셀 감사 | 74529c0386afd05a4ec1c52b5aee8838f5459b1e42b5346dcf1ad31ce0e74a18 |
| G125 합성 요청·현재 표 기하 | 0524bfaef83022cc6433a6c79e341d3b9bc09fd14bfc6a00c3e6bf9078f7234d |

총 109건 통과, 실패·무시 0건이다. EXE SHA-256은 R10 7fd3ec92d10ddff2760ff7418bcbf5099a9e64410e91230f35b380ee1a6a6fbe, CLI f450a06ecb774e417e2a6d18dbe50a9aa17f0fe9cd812f5add3b5ab122eedbdc, 격리 앱 8c4c9ea5df7818d25b9e2e0230f03cb1e11b73b791a7606234a406b2db66ad75다.

G114 제거 진단은 HWP의 섹션 일치와 HWPX 인접 문단의 raw_header_extra 불일치를 각각 예상한다. 구조화 복사·붙여넣기 통과와 별개로 HWPX 제거를 통과 처리하지 않았다. G011은 127.0.0.1 합성 응답만 사용했다. CLI의 D2Coding 미설치 경고로 한글 글리프 렌더링 품질은 미확인이다. 시스템 클립보드, 별도 대화형 PDF 하니스, 정규 릴리스 링크·설치, 한글 2024, 실제 계정·장치는 미실행이다.

원시 명령·지문·stdout/stderr와 종료 코드가 build/task17/bce642348의 check-* 및 r10-run-fresh/approved-hwnd 등에 있다. 재현에는 같은 폴더의 run-with-local-cache.ps1, build-r10.ps1, run-cli-wrapper-targets.ps1, build-isolated-app.ps1, run-approved-hwnd.ps1을 사용한다.
