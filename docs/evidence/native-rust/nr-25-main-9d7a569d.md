# NR-25 9d7a569d 설치 키보드·각주·미주·양식 검수

앱과 래퍼의 기준은 9d7a569d5cc892322519e0f67f02f0d896de2c4e다. 기존 고정 Windows GNU 도구와 worktree 캐시에서 cargo build --locked --offline --release로 3분 26초에 빌드했다. build/nr25/main-9d7a569d/kit의 앱 매니페스트 SHA-256은 ce3cf3ffa81b27e4a27a7c0c61f152f95f5db2862567a9945602cfb5673a6d79다. [영수증](nr-25-9d7a569d/verification-editor-build.json)

Test-InstalledKeyboardNotes.ps1 -BuildRun build/nr25/main-9d7a569d -ScratchDirectory <새 폴더>를 모드 및 대상별 새 PowerShell 격리 세션에서 실행했다. 각주·미주 입력은 저장소의 win32-body-footnote와 win32-body-endnote 픽스처를 복사했다. 양식 시드는 이전 합성 DOCX에서 가져온 HWPX와 설치 CLI로 변환한 HWP다.

- -Mode Style: 하니스와 같은 Right 3회, Shift+Left 2회 후 등록된 메뉴 ID 1515를 호출했다. 단독 실행에서도 창은 열리지 않았다. 설치본 내부의 선택 범위는 관측하지 못했다. 병행 시 한 번은 전경 가드가 입력을 차단했다. 단독 재시도에서는 전경 가드를 통과했다. [단독 로그](nr-25-9d7a569d/style-only.txt) · [이전 하니스 비교](nr-25-main-2e189336-style.md)
- -Mode Notes -Formats hwp 또는 hwpx -Notes footnote 또는 endnote: 설치 HWND가 Right 메시지 2회 또는 3회를 처리한 뒤 메뉴를 실행했다. 각주·미주 창에서 합성 텍스트를 바꿨고 저장·재열기 4건이 통과했다. 원본과 설치 해시가 유지됐다. [HWP 각주](nr-25-9d7a569d/note-0.txt) · [HWPX 각주](nr-25-9d7a569d/note-1.txt) · [HWP 미주](nr-25-9d7a569d/note-2.txt) · [HWPX 미주](nr-25-9d7a569d/note-3.txt)
- -Mode Forms -Formats hwp 또는 hwpx: 두 형식에서 변수 입력, 양식 승인 및 실제 Shell 저장 대화상자까지 도달했다. 파일명을 설정하고 확인 버튼을 호출한 뒤 창이 닫히지 않아 새 사본 생성과 재열기는 확인하지 못했다. 두 양식 원본의 해시는 유지됐다. [HWP](nr-25-9d7a569d/check-1.txt) · [HWPX](nr-25-9d7a569d/check-2.txt)

실제 사용자 프로필, 파일 연결 및 네트워크 정책은 변경하지 않았다. 기존 폐기 LocalAppData 원자 교체와 WinHTTP IPv4 루프백 조건은 그대로 남았다.
