# NR-25/26 9cfcb7a 정규 Windows 설치 검수

작업 17 · 2026-11-25 · Windows x64

제품 `9cfcb7a27865c0f25809861bf65ba50786529190`, 트리 `549fbdb3c9db026655463a872a3371fcaf283b46`, 준비 엔진 `14adbbf83c779371` 255패치를 고정했다. 작업 01의 설치 입력은 `C:/Users/jjome/.codex/worktrees/jueony-01-recovery/jueony/build/rhwp-wrap/package-9cf/package`였다. 소스 아카이브와 엔진 매니페스트를 기존 준비 기록과 대조하고, 패키지의 파일 SHA-256을 인계 커밋 `938c2b762fc0c657ca52f0fc493714e558390e78`과 대조했다. 실행 파일 3종은 작업 17 설치 뒤 다시 검증했다. [소스 준비 근거](nr-25-9cfcb7a-installed-round-preparation.md)

| 파일 | SHA-256 |
| --- | --- |
| `package.json` | `b17a0a9aa26748b374ff8bfd1807580b8f7438519a8ae2dc6d348fe03b812d71` |
| `engine-source.json` | `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23` |
| `jueony-editor-native.exe` | `ba673ef96cbafcfd4847187e7a62ac2bc58ce1e4edc7d6f0b2c302ddeaa8b304` |
| `jueony-doc.exe` | `b2c4f75eac5de82a0de927b7cf72e6649e4b27c0cbea1511cfbf53a520141a48` |
| `jueony-workspace.exe` | `a3c2025ed4d1354dcad269b63bd4c1d9036a7565d7e6a4a04dc814e17c42016c` |

| 검수 | 결과 및 로그 |
| --- | --- |
| N045 오프라인 설치 CLI·GUI | **PASS**. 합성 정책 파일과 8개 고지문 보존, 변조 해시·누락 자산·미선언 주소 거절, 두 형식 설치 CLI 각 2쪽 확인, 두 형식 정규 창 열기·닫기. `n045.log` SHA-256 `2367d94a047ff917c4fcd3beb2237f1c4bbbd560ef39da51e7780baf2d7bcc32`. |
| 공개 메뉴와 사본 저장 | **PASS**. 양형식의 공개 메뉴 번호 `1041/1057/1627/1628/1701/1702`와 상위 메뉴를 대조했다. HWP·HWPX 새 이름 저장, 설치 CLI 각 2쪽, GUI 재열기 및 원본 해시 보존을 확인했다. `public-menu.log` SHA-256 `8db68a1d9b4ae93f3b30330e44647fe4816aa25a66e6a3582addd20a8445d35f`. |
| G063 | **PASS, HWP와 HWPX**. 같은 폐기 업무의 같은 창 탭 두 개에서 원본 중간 쪽을 복사했다. 확인 창에 양쪽 탭 이름이 표시됐고 취소 후 한 번 승인했다. 대상에 쪽 하나와 같은 본문·PNG 바이트/크기가 추가됐다. 저장·재열기 뒤 해시 유지, Undo 한 번으로 대상 복원, 두 원본 및 업무 해시 보존을 확인했다. HWP `g063-hwp.log` SHA-256 `d3ec424a203ca74332f5276f6bfc4ba847af550e1004b68fe091b42bd3377349`, HWPX `g063-retry.log` SHA-256 `3031d2eb29ac1ac7c9e8819d12e2afead853ce948a6f6f835825de918037d74`. |
| N013 | **PASS, HWPX의 읽기 전용 비교**. 파일 선택 취소와 다시 열기, 읽기 전용 컨트롤 및 적용 버튼 부재, 현재 저장 스타일의 ID·이름과 같은 이름/37pt 차이, CLI의 파일·정의 지문과 슬롯 선언을 확인했다. 문서/업무/JSON 해시 보존과 새 번호 배정 파일 부재를 확인했다. 기존 번호 배정 파일이 있는 조건과 직접 정렬 오버라이드는 미실행이다. `n013.log` SHA-256 `e5cffef65f67b9abd967a1f9e10c6249b0d134045113fe9d62e41084bb793ba0`. |
| G086 | **PASS, 전송 동의 취소**. 설치 메뉴에서 합성 모델과 키로 로컬 입력창에서 전송 동의 창까지 이동했다. 대상 URL과 선택 원문을 확인하고 취소했다. 자격증명 디렉터리 생성이 없었고 문서·업무 해시가 유지됐다. 네트워크 승인 또는 후보 응답·적용은 실행하지 않았다. `g086.log` SHA-256 `3863f3d414215f379a181bae8530d646f18c3c51bb527c0d690f7d7a53657be6`. |
| G127 | **PDF 출력 PASS, 편집기 종료 FAIL**. HWPX 저장 선택 취소 후 출력이 없었고, 2·4쪽 모아찍기는 각 A4 한 면에 두 이미지 슬롯을 썼다. PDF 페이지/용지/슬롯은 출력 구조에서 읽었다. 2쪽 배치 SHA-256 `1490607c529fc9c9e0c195155dbcfdf4dc4386202b6b8e61027854c855fcaf7a`, 4쪽 배치 `e360672a42707dbee3332d7d07b4734dbfed2236ae9b80b37fd77ee71a949de7`. 미리보기를 닫고 정규 **창 닫기**를 실행하면 주 창 HWND는 사라졌으나 프로세스가 8초 이내 종료하지 않았다. 검수기가 생성한 자식만 정리했고 원본 HWPX 해시를 별도로 확인했다. `g127-exit.log` SHA-256 `76ba00aea5254ee38da4d4bf86110f55cfcf2f709c7e55fb4c3571564255c0f7`. |

## 재실행

정규 설치 경로와 세 해시를 `build/task17/9cfcb7a/installed.json`에서 읽는다. 각 GUI 검수는 별도 폐기 Known Folder에서 실행한다.

- `test-native-editor-institution-policy-kit.ps1 -GuiSmoke`에 공식 패키지 경로, 매니페스트 지문, `synthetic-policy.json`, `win32-point-memo.hwp/.hwpx`를 지정한다.
- `Verify-NativeInstalledBookmarkMenu.ps1 -CrossTabAndPreviewMenus -SaveAndReopenCopies`에 같은 설치본과 위 양형식 합성 파일을 지정한다.
- `Verify-NativeInstalledEdits.ps1 -Probe CrossTab`와 `Verify-NativeInstalledPreviews.ps1 -Probe Gallery|Candidate|Pdf`에 동일 설치 경로·GUI 지문 및 새 스크래치 경로를 지정한다. Gallery에는 설치 업무 CLI 지문도 지정한다.
- HWP 탭 간 붙이기는 `-Probe CrossTab -Hwp -CliSha256 <설치 문서 CLI 지문>`으로 실행한다. GUI 입출력은 HWP이며 CLI는 별도의 구조 검사용 사본을 만든다. G063의 업무 변경 후 캡처 거절, G127의 기존 대상 경합·HWP 출력은 `NOT_RUN`이다.

일반 저장 사본의 SHA-256은 HWP `573b46fab89e45244043cdec2e927a41276a6ee4d085fe3a0ec687ee0e827ce3`, HWPX `0e31e3afe2f45d22d17a3fd50d32dea9446864097ff3feb8b0f2c582d14ff75d`다. G063 승인/Undo 사본은 각각 HWP `788d887435fa0107d3929647748e93180edfea3f3129ee3ee84068a469924e94` / `430a6b85909e24de265db98dbc3dc24efe26fbc53bddfb2d688a4b16050e9852`, HWPX `9760bd12de0780f33ada1c6ffc72c73390007c4d17b3828b18b77285d6602d6d` / `786941fcae0c8ce5d3efe79da3929d228c3c4fc5cbd722518c118fadc1c0cc48`다.

로그와 출력은 `build/task17/9cfcb7a/`에 보존했다. 정규 빌드는 01번 산출물을 재사용했다. 한글 2024, 물리 입력·IME, 기관망·운영 모델, 클린 OS, 프린터·스풀러는 `NOT_RUN`이다.
