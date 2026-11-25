# NR-25/26 5fc25ea0 정규 설치 AI 제안 동의 취소

작업 17 · 2026-11-25 · Windows x64

제품 `5fc25ea0a6cd18f0a3526c350234d4faf8925bfa`, 트리 `26fe808a2b3f9f41c9668f86df6dc80d57a8fb8d`, 준비 엔진 `14adbbf83c779371`(255패치). 작업 01의 `C:/Users/jjome/.codex/worktrees/jueony-01-recovery/jueony/build/rhwp-wrap/package-5fc25ea0/offline-kit`에서 인계 커밋 `d9d4c0f933a74529cb0c1e8d764d97722092b7ad`의 지문과 대조했다. 해당 키트의 `Install-NativeEditorPortable.ps1`로 작업 17의 고유 경로 `build/task17/5fc25ea0/install-17/Jueony-0.1.0-win-x64`에 설치했다. 설치된 실행 파일 3종의 지문도 일치했다. 설치 영수증은 `build/task17/5fc25ea0/installed.json`에 있다.

| 파일 | SHA-256 |
| --- | --- |
| 제품 아카이브 | `4111007da3c3c6b10c88b3b3d26e9e8ae6f78aff873ba002bf76bd48ade2c38a` |
| 엔진 매니페스트 | `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23` |
| `package.json` | `e2610074d626e12f890e0e073ff9eebcfe595c490451222f787cd571d78ba5c4` |
| `jueony-editor-native.exe` | `c0feefc04080dcc83dbe9e28630bc591499348bc22e9853eb5c8af8c2b670324` |
| `jueony-doc.exe` | `006026cfe6e1d449065ae8bd994e5aa7935a665921fe9a9c1b2511ac8926b312` |
| `jueony-workspace.exe` | `be252a52256ca38859843596db1abd2d87a271245d1aa136db855ccf906a18f8` |

HWP·HWPX 정규 창에서 아래 7개 공개 명령이 AI 메뉴에 있음을 확인했다. `1647`은 두 창 모두에 없었다. 두 형식을 각각 새 이름으로 저장하고 설치 CLI로 2쪽을 확인한 뒤 정규 GUI에서 재열었다. 원본과 재열기 전후 사본이 보존됐다. `menus.log` SHA-256은 `2908e64428a01e50fef15b1c6688862420df22b45a2358e18fa11a3d3406186f`다.

각 동의 검수는 새 폐기 프로필에서 합성 HWPX를 사용했다. 정규 입력 창에서 합성 키를 입력하고 외부 전송 동의 창의 소유자와 목적지·문구를 확인한 뒤 **취소**했다. 응답 창과 자격증명 디렉터리는 생성되지 않았다. 일곱 실행은 종료 코드 `0`으로 끝났고 합성 업무 및 문서 원본·사본 지문을 보존했다.

| 메뉴 | 합성 입력 및 결과 | 로그 SHA-256 |
| --- | --- | --- |
| A009 `1641` | 두 문단 합성 HWPX의 기본 스타일을 새 ID로 복제하고 대상 문단에 연결한 `style-synthetic.hwpx`로 이름 입력 후 취소 | `a009-final.log` `c462d1e3e38afa690e88ac089a956e8f899c9d2bb92e4eb86e2256bc96f0a68f` |
| A033 `1642` | `a048-exact-split.hwpx` 셀 DIP `148,138`에서 너비 입력 후 취소 | `a033.log` `4fb21062239831fd2a7822f35caf7d1ce8b24c9d2162c6a29592f10be966cbc7` |
| A035 `1645` | 같은 셀에서 빈 행 제안 취소 | `a035.log` `85b200aeb68956b10c135025c3dec3550cfd2411a38376d82d174c28e89f6617` |
| A036 `1646` | `narrow-table.hwpx` 셀 DIP `147,166`에서 빈 열 제안 취소 | `a036-final.log` `2fc157abd20cef67b0cd73d0543da5eff74cdc5fa6e153496fcf49ed939eed2a` |
| A045 `1643` | 합성 두 쪽 본문에 한 줄 초기 제안 입력 후 취소 | `a045.log` `eafc6cd1e04027022f947ac481debdc1759a61d5a7847bc64adec6dd2ef59f32` |
| A046 `1644` | 같은 합성 사본에 정규 바탕쪽 메뉴로 한 줄을 만든 뒤 삭제 제안 취소. 합성 편집은 Undo 후 저장하지 않고 닫았다. | `a046-final.log` `46ae2f83e4e573a7916217130763fce4ba4afe25a118d3d8b709ff5e99c54dd2` |
| G086 `1702` | 합성 선택 본문 `총사업비`를 검토하고 동의 취소 | `g086.log` `4495bb357e0c9151934eb295afcc2a80d8402d423be06235be5e214ef9ad72f8` |

재현은 `Verify-NativeInstalledBookmarkMenu.ps1 -AgentProposalMenus -AgentColumnInsertionMenu -AbsentCommandIds 1647 -SaveAndReopenCopies` 및 `Verify-NativeInstalledPreviews.ps1 -Probe Candidate -ConsentMenu <ID>`를 사용한다. A046은 `-SeedConsentMasterLine`을 추가한다. A009 입력 `style-synthetic.hwpx` SHA-256은 `b804bf146ed4bcc89df5ce8b2bd4af54e8345f6f77b8366a92f3f1399aea3bc1`이다. 첫 A009의 더 복잡한 합성 문서는 스타일 참조 가드에 걸려 별도 보존했다.

HWP의 동의 창 실행, G091 세 번째 쪽 복구, N009 저장 SUM 버튼, 모의 제공자 응답·편집 적용은 `NOT_RUN`이다. 새 Rust 빌드와 운영 연결은 하지 않았다. 로그와 합성 사본은 작업트리의 `build/task17/5fc25ea0/` 아래에 있다.
