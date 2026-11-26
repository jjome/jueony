# NR-18 G091 같은 업무의 두 글상자 복구 탭

기준 `9742ce727`. HWP·HWPX 각각 같은 합성 업무에서 두 탭을 연다. 첫 탭은 두 번째 직속 Rectangle의 역선택을 저장하고, 둘째 탭은 그 Rectangle이 회전된 별도 문서에서 다른 Rectangle을 선택한다. 두 탭에는 파일에 저장하지 않은 서로 다른 본문을 둔다. 제품 복구 타이머가 활성·백그라운드 탭의 초안을 게시한 뒤 업무 ID, 별도 초안, 본문, 선택 갖춤 여부를 확인한다. 복구본을 해당 탭에서 각각 열고 다시 전환하여 선택이 다른 탭으로 넘어가지 않는지 확인한다.

오프라인 Windows GNU 캐시의 엔진 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`, 준비 ID `2d33cc40da36477e`, 패치 256개를 대조했다. `build/rhwp-wrap/g091-tab-recovery-9742ce727`에 명령과 로그가 있다. 승인된 한 번의 앱 링크는 `link-only.ps1`, 타입 검사는 `check.ps1`이다. 별도 데스크톱을 생성할 수 있는 셸에서 `TEMP`, `TMP`를 해당 출력의 `profiles`에 설정하고 다음 표적을 실행한다.

```powershell
& "$out/window.exe" --exact window::window_tabs_test::window_table_caption_test::same_workspace_dirty_tabs_restore_only_their_own_text_box_selection --nocapture --test-threads=1
```
Windows GNU 타입 검사와 승인된 단일 링크가 통과했다. 격리 Win32 표적 1건이 HWP·HWPX 모두에서 통과했다. 두 업무 초안은 같은 업무 ID로 게시됐고 각자의 본문만 포함했다. 첫 탭의 역방향 선택은 해당 탭에서 복원됐고 둘째 탭은 선택 없이 복원됐다. 두 디스크 원본 바이트가 유지됐다. `isolated-g091.log`, `typecheck.log`, `link.log`, `cache.log`에 근거가 있다. 이번 두 탭 표적은 같은 프로세스에서 복구했으며 새 프로세스·설치본·운영 프로필은 실행하지 않았다.
