# NR-17 버전 이력 창에서 이름 붙이기

기준 `e72f2414`. 왼쪽 업무 영역의 현재 문서 버전 이력에서 행을 선택하고 **이름 붙이기**를 누른다. 이름 저장과 취소는 별도 입력 모달에서 처리한다. 저장·취소 후 이력으로 돌아간다. 같은 버전에 같은 이름을 다시 저장할 수 있고, 다른 버전이 그 이름을 사용하면 목록에서 충돌을 알린다.

확정 직전에 활성 업무의 스냅샷과 쓰기 가드를 검증한다. 현재 탭과 리비전, 실제 파일 바인딩의 영구 문서 ID와 HWP/HWPX 형식을 다시 확인하고, Git API가 표시 행의 정확한 VersionId를 검사한다. 목록은 이전 저장 시각을 유지하고, 현재본 비교와 두 저장본 비교는 선택한 행의 표시 이름을 사용한다. 저장된 스냅샷과 사건 ID를 유지하며 편집기에는 편집 이력을 만들지 않는다.

검증은 Windows GNU 1.93.1 오프라인 기존 캐시를 사용하는 격리 앱 표적이다. worktree의 `build/rhwp-wrap/nr17-history-label-ui-e72f2414/build.ps1`로 링크하고, 별도 데스크톱 생성이 가능한 셸에서 `TEMP`·`TMP`를 그 폴더의 `profiles`에 지정한다.

```powershell
& "$out/window.exe" --exact window::history_comparison::tests::history_pane_compares_two_saved_versions_in_both_formats --nocapture --test-threads=1
```

확장 Win32 표적 1건과 기존 현재본 비교 회귀 2건이 통과했다. 두 형식에서 한글 이름을 저장한 뒤 이력 목록과 양쪽 비교 흐름에서 읽었다. 입력 중 활성 업무나 탭을 바꿨을 때 이름 저장을 거절했고, 취소와 동일 이름 재시도, 다른 행의 기존 이름 및 별도 Git 핸들의 선점 경합을 확인했다. 기존 사건과 시간, 디스크 바이트가 유지됐고 Undo/Redo와 기존 비교 셀 이동도 통과했다. 로그는 `history-label-ui.log`, `current-comparison-regression.log`다. 정규 설치본이나 복원 서비스는 실행하지 않았다.
