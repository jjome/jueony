# NR-16/17 업무 문서 이력 비교

기준 제품 `0c33e738873364b8ee6898a4784ed4ed7e1e219b`. 좌측 패널 연결 시 `WindowState::compare_workspace_version(hwnd, store, tab, workspace, document, format)`에 활성 탭 ID와 해당 업무의 유효 문서 ID를 전달한다. 호출자가 영구 문서 ID를 해석한다. 핸들러는 기존 파일 명령과 같은 모달 가드를 획득한 뒤 현재 리비전을 캡처한다. 버전 선택 후 탭·리비전과 활성 업무를 다시 확인한다.

선택한 바이트를 별도의 `Jueony::open_document`로 메모리에서 연다. 기존 파일 비교 창과 `Preview::follow_comparison`을 재사용하며, 현재 열린 문서가 왼쪽이자 이동 대상이다. 비교 창이 반환된 뒤 TSF·탭·업무와 리비전을 검사하고 현재 문서의 본문 문단 또는 일반 표 셀로 이동한다. 왼쪽 패널 이벤트 배선은 안정 문서 ID 및 일반 저장 기록 연결에 의존한다.

Windows GNU 1.93.1 기존 오프라인 캐시로 실행한다. 지정 worktree의 `build/rhwp-wrap/nr16-history-compare-0c33e738`에서 `library.ps1`과 `build.ps1`을 사용한다. `TEMP`와 `TMP`를 그 폴더의 `profiles`로 놓고 별도 테스트 데스크톱 생성이 허용된 셸에서 아래 표적을 실행한다.

```powershell
& "$out/window.exe" --exact window::comparison_test::workspace_history_comparison_jumps_without_editing_or_consuming_undo --nocapture --test-threads=1
```

실제 Win32 표적 1건이 통과했다. HWP·HWPX마다 합성 Git 이력을 선택하고, 현재 문서에만 있는 편집과 표 셀 내용의 차이를 비교했다. 두 이동 행에서 현재 문서의 정확한 문단과 2행 1열 셀로 이동했으며 같은 탭·리비전·미저장 상태를 유지했다. 이동 뒤 Undo/Redo가 원래 편집을 왕복했고 디스크 원본과 Git 버전 바이트가 일치했다. 최초 검수 입력은 표가 다음 문단으로 분리된 것을 반영해 수정했다. 결과는 `isolated-history-comparison.log`, 빌드와 메모리 검사는 `build.log`, `memory.log`에 있다. 정규 설치본과 전체 테스트 모음은 미실행이다.
