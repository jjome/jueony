# NR-26 39차 Windows 통합 검수

기준 `6089c4e8dc26a65e8ea956adaf29e89c85b74269`. 후속 `9e7290078`까지 apps·engine 변경 경로는 0이다. 38차 테스트 소스 `ebe76ca90`와 39차 기준의 Tauri 공통 저장소, 네이티브 파일 어댑터, HWND 문서 뷰에 바이트 차이가 없음을 대조했다. 순서대로 저장 `314da3aee 15213ed83`, 복구 `fd578316b`, A033 `296fbfb31`, R10 `dff7f4428`, N005 `006218056 ece46b6da`를 적용했다. 준비 소스 `45672dfe0af33dbca4758f46573d5148fd4e8830`, 아카이브 SHA-256 `ab7aea1ca77b75d16bc032e0b490d11d2e78849609a114297fc15d5ad725ab36`.

지정 `684179d2`만 추가한 최종 소스 `2aecf3ed3b4cf0e8f46609a749d37d1caba160d6`, 트리 `88756838c7f0948937034fabc536cb2f3069d0ac`, 아카이브 SHA-256 `81ba4b4861d0e273ca4a20f8157008191010f53bef27e100b1376dde6312be9f`. 공식 257패치 `ccf528d99a449241` 매니페스트 SHA-256 `51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390`. 메뉴 파일은 38차와 일치, ID 296개 중복 0. 38차 원시 성공·실패, 모든 준비 스냅샷, a4e15142 ZIP·영수증과 이전 키트를 포함한 2061개 경로 지문을 보존 입력에 넣었다.

`build/nr26/batch39-final/run-core-approved.ps1 -IsolatedSlotConfirmed`로 진행했다. Windows GNU Cargo `--release --locked --offline --jobs 1`, 격리 앱은 `native-isolated-desktop-tests,model-loopback-tests` 기능과 단일 저메모리 링크를 사용한다. R10 외부 시험기의 파일 전체 cfg는 Windows 및 격리 기능 비활성이므로 `run-file.ps1`은 기본 기능에서 빌드한다. 각 표적은 등록을 확인하고 합성 폐기 프로필의 별도 프로세스에서 단일 정확 이름으로 실행한다. 19200 HWPX 폭 거절은 별도 FQN 없이 2×4·4×4 양성 표적 내부의 수동·Agent 음성 대조다. 운영 설치, 실제 사용자 파일·계정·외부 전송은 범위 밖이다.

## 최초 고정 실행 결과

일반·격리 타입, 격리 앱 단일 링크 및 HWND 드라이버 모두 종료 0이었다. 등록된 HWND 14개 각각 `--exact --include-ignored --test-threads=1 --nocapture` 실행, **14/14 통과**.

| 범위 | 결과 |
| --- | --- |
| N032 검증 읽기 불확실 재시도, 일반 저장, 보호 원본 및 보호 사본 양형식 대조 | 6/6 Win32 통과 |
| G091 직접 서식 글상자 캐럿 및 두 미저장 탭 복구 | 2/2 Win32 통과 |
| R10 OpenAI 본문 재작성 합성 루프백 | 1/1 Win32 통과 |
| N005 24000 폭의 HWP/HWPX 2×4·4×4와 HWPX 4×2 대조 | 5/5 Win32 통과. HWPX 신규 두 로그 모두 19200 폭에서 전송 전 거절 및 원본·Undo 보존을 기록 |
| 기본 라이브러리 | 3/3. 보호 원본 저장 불확실 결과, 양형식 포트의 공유 실패 후 재열기 필요, 병합 비교 대조 |
| A033 행 높이 승인·양형식 비교 | 1/1 별도 실행. 기본 라이브러리에서는 NOT_LISTED, 이미 링크한 격리 테스트 앱에 정확 FQN으로 등록돼 재사용 |
| 기본 R10 파일 `r10_context_permission_and_review_lifetime` | 빌드 101, 런타임 미실행 |

R10 외부 하니스는 격리 플래그를 제거한 올바른 기본 기능으로 실행했다. `row_height_tests.rs:84–85`가 새로 참조하는 `crate::comparison_text`가 해당 외부 시험 크레이트에 없어 E0433 두 건과 87행의 후속 E0282가 발생했다. 제품 앱에는 모듈이 등록되어 있고 A033의 실제 앱 실행은 통과했다. 외부 시험 크레이트에 기존 모듈을 등록하는 하니스 수정이 다음 후보이며 이 고정 검수에는 적용하지 않았다.

두 실행 뒤 보존 경로와 지문 2061개가 각각 차이 0, 39차 시료 12개도 차이 0이었다. 한글 2024, 실계정, 운영 설치와 물리 입력·프린터는 미실행이다.

| build/nr26/batch39-final 파일 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | e0e996cd6357412206f1845d526859e0fd5c6032cb45b0fc720e852dd1abb399 |
| hwnd-results.json (FQN, 종료 코드, 출력 지문) | ebe6a4625b5f962154c3bd3de5244f7ac728ec17a25e4ef85d9adf2f02fd0975 |
| optional-default-lib.exe | 403e71444882fc384c828e276b966c7ebb652782d0f777a042c4b156d5d6448e |
| a033-app.log | 1f9b76e8c2991ae6dd7a375a4cd56c08936b91f02f8898c331f4f9d0289e1a95 |
| optional-default-r10.stderr.log | e5042faab301f46b784de9e1c28903a4f9f66d1180b5b887a656b1d3d342ed32 |
| approved-hwnd/n032_bound_save_retry_reports_unknown_in_native_hwnd.stdout.log | 2739369828b0c32960efc8721ffdbf6710167ae7a0beb7e1248c6f402dd1fad1 |
