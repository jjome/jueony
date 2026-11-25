# NR-26 작업 01 설치 GUI의 업무 문서 이력 비교

고정 설치 기준은 `888b4e2b20178d80a9b04635527487f28f5a83fc`다. 작업 16이 만든 `C:/Users/jjome/.codex/worktrees/c923/jueony/build/nr25/release-888b4e2b`의 포터블 설치 GUI와 키트 GUI가 모두 SHA-256 `3d054070d3b9b4af12727f2f4868cc3c89cf3d7e5452680252eb0f04706eae3e`였다. 키트 `package.json`은 `af81d7839ba7cca22f442e15294d7cd0f59cf6063edd331f162998e61ea8b9f8`였고, 설치 CLI 두 개의 지문도 [릴리스 근거](nr-25-888b4e2b-release-inputs.md)와 일치했다.

고정 소스의 기존 포터블 검수 스크립트에서 Windows Known Folder와 HWND 메뉴 드라이버를 재사용했다. 현재 프로세스에 빈 폐기용 Codex Known Folder가 제공됐다. `LOCALAPPDATA`를 바꾸는 별도 프로세스 대조에서 `SHGetKnownFolderPath`는 바뀌지 않았다. 데스크톱은 가시 윈도우 스테이션의 `WinSta0\Default`였으며, 제공된 격리 데스크톱은 확인되지 않았다. 드라이버는 이 지점에서 종료 코드 1로 중단했다. 편집기 시작, 합성 업무 생성, GUI 저장 및 비교는 미실행이다.

작업트리의 `build/rhwp-wrap/validation-888b4e2b-history`에 `installed-history.ps1`, 고정 소스의 `portable-helper.ps1`, 자산·시료 해시, `isolation.log`, `driver.log`, `driver-exit.log`를 보관했다. 드라이버는 자산 해시와 두 격리 조건을 먼저 검사한다. 이후 분기는 합성 업무 루트에서 HWP·HWPX 사본에 정상 저장을 두 번 수행하고 업무 패널의 현재 문서 버전 이력 버튼(1706), 이력 목록(100), 비교 목록(110)을 확인하도록 구성했다. 비교 창을 닫은 뒤 합성 입력 및 마지막 저장 바이트를 대조한다. 이 GUI 분기의 실제 동작은 제공된 폐기 프로필과 격리 데스크톱이 동시에 있는 실행 환경에서 확인해야 한다. 새 Cargo 빌드나 설치, 레지스트리 및 파일 연결 변경은 없었다.

후속 검수에서 저장소의 `on_worker_desktop`이 사용하는 것과 같은 `CreateDesktopW` 호출 및 접근 마스크 `0x0087`을 재사용했다. 드라이버 자식은 임시 데스크톱 생성이 성공한 경우에만 `STARTUPINFO.lpDesktop`으로 그 데스크톱에 연결하도록 구성했다. 폐기 Known Folder를 확인한 실행 환경에서 `CreateDesktopW`가 Win32 `5 (ERROR_ACCESS_DENIED)`를 반환했다. 자식 기동 전 종료했으며 창 메시지를 전송하지 않았다. 원시 로그는 같은 경로의 `private-desktop.log`, 실행기는 `launch-private.ps1`이다.

정식 권한 승인으로 호스트에서 임시 데스크톱 생성과 즉시 닫기만 검사했다. `CreateDesktopW`와 `CloseDesktop`이 모두 성공했다. 이후 승인된 읽기 전용 Known Folder 대조에서 호스트는 Codex 폐기 프로필 패턴을 충족하지 않았고, 샌드박스와 동일한 폐기 프로필을 사용할 수 없었다. 일반 프로필 경로는 출력하거나 열지 않았고 GUI도 실행하지 않았다. `desktop-preflight-host.log`와 `profile-preflight-match.log`를 보존했다. 저장·이력 비교는 동일 실행 컨텍스트가 임시 데스크톱 권한과 폐기 Known Folder를 함께 제공할 때 재개한다.
