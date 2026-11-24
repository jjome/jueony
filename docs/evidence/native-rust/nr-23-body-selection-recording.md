# N039 본문 선택 치환 기록과 재생

기준은 9d255e6e다. 한 일반 본문 문단의 텍스트를 선택하고 업무 반복 치환 목록에서 정의를 고른 뒤 본문 선택 치환 기록을 누른다. 변수로 해석한 찾을 문구는 선택 전체와 일치해야 한다. 변경 전후 텍스트를 검토하고 승인하면 한 번 편집한 뒤 해당 업무 정의 이름으로 기록을 저장한다. 녹화 범위는 이 승인 한 건이다.

본문 선택 기록 실행은 기존 저장소에서 명령 한 건을 읽는다. 동일한 구역·문단·UTF-8 범위와 편집 전 문단 전체가 일치해야 검토한다. 승인 토큰은 편집기 및 문서 리비전에 묶이고 적용 직전에 현재 선택을 다시 확인한다. 오류 또는 취소 시 본문과 이력은 그대로다. 적용이 성공하면 한 번의 Undo로 돌아갈 수 있다. 기록 저장이 실패하면 편집과 저장 결과를 각각 알리며 편집은 한 번의 Undo로 복구할 수 있다. 기존 스키마 1 본문 범위 기록을 재사용한다. 기록에는 재생에 필요한 편집 전 문단과 치환 문자열이 들어간다.

## Windows 검증

Windows GNU에서 현재 래퍼와 편집기를 준비 엔진 캐시로 빌드했다. 격리 데스크톱에서 아래 표적을 실행한다.

```powershell
$out = 'build/rhwp-wrap/nr23-n039'
& "$out/window-tests.exe" nr23_win32 --include-ignored --test-threads=1
& "$out/window-tests.exe" native_basic_drafts_review_save_and_reopen_hwpx --include-ignored --test-threads=1
```

첫 표적은 합성 HWP·HWPX의 실제 승인 모달, 취소, 잘못된 선택과 오래된 승인 거절, 한 번의 Undo, 업무 기록을 다시 읽어 실행한 결과의 별도 파일 저장 및 재열기를 확인한다. 업무 버튼 전체를 한 번에 구동하는 별도 종단간, 클립보드나 키 입력의 자동 녹화, 다문단 및 표 내부 선택은 이번 범위 밖이다. 로그는 같은 디렉터리의 build.log와 desktop.log다.
위 두 Windows 표적이 각각 통과했다.

## 문단 가운데 정렬 기록

b4ba077f에서 기존 문단 정렬 포트에 한 명령을 연결했다. 일반 본문 문단의 캐럿에서 문단 가운데 정렬 기록을 선택하면 구역, 문단, 원문, 기존 정렬 및 적용할 정렬을 검토한다. 승인한 기록은 해당 업무의 정의 이름으로 저장한다. 문단 정렬 기록 실행에서 다시 검토하고 승인하면 한 번의 편집으로 가운데 정렬을 적용한다.

캡처한 문단 주소, 원문과 이전 정렬이 모두 일치해야 한다. 승인 적용 시 같은 편집기와 문서 리비전 및 현재 문단을 확인한다. 빈 문단, 표가 놓인 문단, 이미 가운데 정렬된 대상은 제외한다. 기록 취소와 동명 충돌은 편집 이력을 만들지 않는다. 기존 명령 태그와 스키마 1–6을 유지하고 새 명령이 들어 있는 기록에만 스키마 7을 사용한다.

### Windows 검증

```powershell
$out = 'build/rhwp-wrap/nr23-alignment'
& "$out/window-tests.exe" native_center_paragraph_recipe_replays_with_one_undo --include-ignored --test-threads=1
& "$out/window-tests.exe" native_cell_recording_replays_in_both_formats_and_rejects_complex_cell --include-ignored --test-threads=1
& "$out/window-tests.exe" native_blank_table_recipe_creates_one_undoable_table --include-ignored --test-threads=1
& "$out/window-tests.exe" nr23_win32 --include-ignored --test-threads=1
```

합성 HWP·HWPX에서 실제 업무 메뉴, 기록·실행 취소, 동명 충돌, 원문이 다른 문단, 동일 내용의 다른 탭 및 오래된 리비전의 승인 거절, 사본 저장·재열기와 한 번의 Undo를 확인한다. 다른 정렬 방향, 다문단 서식 기록, 실제 사용자 프로필과 설치 패키지는 검사하지 않는다. 로그는 같은 디렉터리의 build.log와 desktop.log다.
Windows GNU 빌드와 위 표적 4개가 통과했다. 같은 바이너리에서 native_background_recording_menu_round_trip도 통과했다.
