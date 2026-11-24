# G087 빈 표 업무 레시피

기준은 ec676e5e다. 업무 반복 치환 목록에서 기존 정의를 고르고 빈 표 레시피 저장을 누른다. 본문의 빈 문단 첫 위치에서 기존 표 입력 창의 행·열·선택 너비를 사용한다. 저장은 업무 기록만 갱신한다. 같은 이름과 같은 값은 멱등이며, 기존 기록과 다른 값 또는 다른 종류를 같은 이름에 저장하면 충돌을 반환한다.

실행 시 해당 업무에서 기록을 읽고 캡처한 구역·문단이 여전히 표 없는 빈 문단인지 확인한다. 검토는 대상, 행·열, 너비를 표시한다. 승인 뒤 편집기·문서 버전·캐럿을 재검증하고 기존 표 삽입 포트를 한 번 호출한다. 0행·0열, 축당 256 초과, 총 셀 4096 초과는 허용하지 않는다. 너비와 배치의 문서별 검증은 기존 표 포트가 수행한다. 없는 기록, 취소, 기존 표나 다른 좌표에는 편집 이력을 만들지 않는다. 새 명령을 포함하는 기록만 스키마 6을 사용한다.

## Windows

```powershell
$out = 'build/rhwp-wrap/nr23-g087'
& "$out/window-tests.exe" native_blank_table_recipe_creates_one_undoable_table --include-ignored --test-threads=1
& "$out/window-tests.exe" native_business_form_menu_saves_only_approved_new_paths --include-ignored --test-threads=1
```

격리 업무에서 HWP·HWPX 각각의 기록 부재, 0행 거절, 승인 취소, 동명 저장 충돌, 기존 표가 있는 대상 거절, 단일 Undo, 사본 저장·재열기를 확인한다. 설치 패키지와 기관 프로필은 실행하지 않는다. 로그는 같은 폴더의 build.log와 desktop.log다.

Windows GNU 테스트 빌드와 Win32 표적 4개가 통과했다. 빈 표, 기존 양식 사본, 본문·구역을 포함하는 nr23_win32, 구역 배경 메뉴를 실행했다. 새 업무에서 앞선 업무와 같은 이름의 기록을 조회했을 때 기록이 없음을 확인했다. 시험의 성공 경로는 자동 너비를 사용했다.
