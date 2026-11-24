# 작업 02 소프트웨어 검증 마감

검증 기준은 로컬 main `2e189336e6ca23a8ab79fd7e76d8a278a1331755`이다. 같은 쪽 스크롤 회귀 `2f6389ef`와 본문·표 찾기 통합 `f71f6bae`가 포함된다.

| 범위 | 결과 | 확인 내용 |
| --- | --- | --- |
| NR-04/G110 여러 문단 선택·붙여넣기 | 통과 | HWP·HWPX에서 같은 쪽·섹션의 Shift+좌우 선택, 스크롤 상·하한에서 선택과 버전 유지, 포커스 복귀, 주입 붙여넣기, 삭제·Undo 및 저장·재열기를 확인했다. |
| NR-04/G019 TSF 소프트웨어 경로 | 통과 | 비활성 Win32 데스크톱의 TSF 콜백 3건에서 포커스 상실 후 취소, 원래 셀에서 확정, 탭 전환과 이전 문서의 지연 콜백 차단을 확인했다. TextStore 단위 검사 7건도 통과했다. |
| NR-10/G109 본문·표 찾기와 교체 | 통과 | HWP·HWPX에서 Ctrl+F/H 범위 선택, 직접·중첩 셀 이동과 강조, F5 블록, 교체, 보호 셀 거절, Undo/Redo를 확인했다. |
| 쪽을 넘는 여러 문단 선택 | 미지원 | 선택 끝점의 페이지 인덱스가 다르면 기존 여러 문단 선택 경로가 범위를 거절한다. 스크롤 검사는 같은 쪽의 뷰포트 상·하한을 다룬다. |
| G019 물리 두벌식 | NOT_RUN | Microsoft 한국어 두벌식이 활성화된 전용 포그라운드 Windows 입력 세션이 필요하다. 같은 문자열을 확정하거나 취소했을 때의 실제 IME 이벤트 순서와 선택 복원은 재검증 대상이다. [재현 절차](nr-04-ime-focus-retest.md) |
| 두 프로세스 간 실제 Windows 클립보드 | NOT_RUN | 기존 최소 권한 검사는 `CreateWindowStationW` 오류 5로 클립보드 접근 전에 중단됐다. 새 비대화형 스테이션을 만들 수 있는 관리자 권한 검수 프로세스가 필요하다. [격리 계약과 제한](nr-04-multi-paragraph-selection-windows.md) |

캐시를 사용해 재빌드한 테스트 실행 파일에서 편집 회귀 22건과 찾기 회귀 1건이 통과했다. 실제 입력 데스크톱과 사용자 클립보드에 접근하거나 키보드 설정을 바꾸지 않았다.

```powershell
$exe = 'build/rhwp-wrap/parallel-02/scroll_win32.exe'
& $exe native_reverse_body_span_paste_and_focus_loss_roundtrip_both_formats 'clipboard::tests::' 'selection::tests::' 'text_store::tests::' g019_ --nocapture --test-threads=1
& $exe scoped_cell_find_on_native_desktop --ignored --nocapture --test-threads=1
```

로컬 로그는 작업 트리의 무시 경로 `build/rhwp-wrap/parallel-02/`에 있다. 파일은 `2e189336-build.log`, `2e189336-editing.log`, `2e189336-find.log`이다.
