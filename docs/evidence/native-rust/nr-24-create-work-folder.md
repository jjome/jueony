# NR-24 작업 폴더 안에 새 폴더 만들기

기준 `54b9b55b`. 업무 파일 트리의 루트와 하위 폴더 우클릭 메뉴에 **새 폴더**를 추가했다. 보호된 폴더에서는 이 항목이 비활성이다. 입력창 확인 후 업무 리비전, 선택 행, 부모 폴더 ID와 경로를 다시 확인한다. 기존 `WorkspaceMutations`의 경로·조상 및 수정 금지 검사를 이용하고, 부모 핸들을 유지한 채 `create_dir`로 한 단계만 생성한다. 같은 이름의 파일이나 폴더를 덮어쓰지 않는다. 성공하면 부모를 펼치고 생성한 행을 선택한다. 디스크 생성 후 트리 갱신에 실패하면 상태줄에서 두 결과를 구분한다.

오프라인 Windows GNU 검증은 기존 256패치 엔진 및 Git 의존성 캐시와 합성 폴더, 폐기 프로필만 사용한다. 일반 설치 GUI, 포인터 우클릭 종단 및 전체 Cargo는 범위 밖이다.

최종 표적 3건 통과. 서비스 1건은 늦은 조상 보호, 업무 전환, 실제 junction, 같은 경로의 부모 교체, 동명 파일·폴더 및 경로 입력 거절을 확인했다. HWND 1건은 실제 이름 입력창의 취소·입력 중 설정된 보호·동명·빈 루트와 펼친 루트에서의 새 폴더 선택을 검증했다. 메뉴 1건은 폴더 항목과 보호 상태의 비활성화를 확인했다. HWND 표적은 팝업과 같은 컨트롤러를 호출한다.

```powershell
& build/nr24-create-folder/build-core.ps1
& build/nr24-create-folder/core.exe nr24_create_folder_rechecks --test-threads=1 --nocapture
& build/nr24-create-folder/build-menu.ps1
& build/nr24-create-folder/menu.exe nr24_create_folder_uses --test-threads=1 --nocapture
& build/nr24-create-folder/menu.exe native_popup_displays_inherited --test-threads=1
```

실행 로그는 `build/nr24-create-folder/core.log`와 `menu.log`에 있다.
