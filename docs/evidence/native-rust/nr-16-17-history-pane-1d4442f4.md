# NR-16/17 왼쪽 업무 영역의 현재 문서 이력

기준 `1d4442f4`에는 `2b7e0ed3`의 일반 저장용 영구 ID와 `compare_workspace_version`이 포함돼 있다. 업무 관리 버튼 아래 **현재 문서 버전 이력** 버튼을 추가했다. 버튼은 실제 활성 탭의 파일 바인딩과 활성 업무의 작업 루트를 확인하고, `Jueony::workspace_history_document_id`가 반환한 ID를 기존 비교 핸들러에 전달한다. 진입점이 이미 바쁜 창을 검사하고, 모달 가드 획득은 비교 핸들러가 맡는다.

미바인딩 문서에는 먼저 저장하라는 안내, 활성 업무 밖 문서에는 소유 범위 안내, ID를 찾을 수 없는 파일에는 저장 이력이 없다는 안내를 표시한다. 등록은 됐지만 버전 행이 없는 경우는 기존 이력 창이 빈 목록 안내를 표시한다.

Windows GNU 1.93.1과 기존 오프라인 캐시에서 `build/rhwp-wrap/nr16-history-pane-1d4442f4/library.ps1`, `build.ps1`로 앱 표적을 링크한다. 그 폴더의 `profiles`를 `TEMP`, `TMP`로 지정하고 별도 데스크톱 생성이 허용된 셸에서 다음 시험을 실행한다.

```powershell
& "$out/window.exe" --exact window::comparison_test::workspace_pane_opens_history_after_normal_save_in_both_formats --nocapture --test-threads=1
```

오프라인 Windows GNU 빌드와 격리 Win32 표적 1건이 통과했다. 실제 버튼의 `BM_CLICK`으로 미바인딩·이력 없음·타 업무 안내를 확인했다. 양형식에서 현재 탭의 본문을 편집하고 일반 저장 명령으로 디스크와 실제 Git 이력에 같은 바이트를 기록했다. 이후 수정한 표 셀에서 본문으로 돌아간 상태로 이력 버튼을 눌러 Git 버전을 고르고 2행 1열로 이동했다. 리비전과 미저장 상태 및 디스크 원본이 보존됐다. 최초 시험 데이터는 표 전용 문단의 문자 입력이 거절되어 저장할 변경이 없었다. 일반 본문과 별도 표를 갖춘 합성 파일로 바로잡았다. 결과는 `isolated-pane-history.log`, 초기 진단은 `diagnostic-pane-history.log`에 있다. 설치본 및 전체 회귀는 미실행이다.
