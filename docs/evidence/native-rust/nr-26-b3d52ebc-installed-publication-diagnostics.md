# NR-26 b3d52ebc 정규 설치 N038·N015 게시 진단

제품 `b3d52ebc01b7e73cd47c9a6aec125428bd99981a`, 트리 `8bd1aad62ed5927d7e648974a082ead3e46fd0a7`. 작업 01의 검사·빌드·패키지 종료 0을 기준으로 공식 오프라인 키트를 작업트리의 새 폐기 루트에 설치했다. 키트와 설치본의 네 SHA-256을 각각 대조했다.

| 파일 | SHA-256 |
| --- | --- |
| package.json | 8eea7c85e35784a5a692232da239f7ef7e010bce2ccd0941e893c830cd73b54e |
| jueony-editor-native.exe | c0a0f7ba6393eb208185a820aa06bc8db212ed1144f8441a40dc2a639e59d215 |
| jueony-doc.exe | 873600141dfab641befaf3a79f9dd099caf0cd0eaf56e3234fe8d7609803486f |
| jueony-workspace.exe | 0d55531bdba90daa3de318464bf652471a73d7e10ea88d1bb5bad0db69ee6185 |

각 기능·형식별 빈 폐기 Known Folder에서 소유 HWND 메시지로 실행했다. 총 편집기 12개가 정상 종료 코드 0을 반환했다. 운영 프로필·ACL·전역 키 입력·새 빌드 없이 실행했다.

- **N038 HWP·HWPX.** 저장된 매크로의 빈 행 명령이 편집기 소유 검토창을 열었다. 취소 때 기록이 생성되지 않았고, 승인 때 두 프로세스 모두 `macro-store: publish kind=PermissionDenied os=Some(5)`를 남겼다. 승인 후 기록 파일이 없고 행 삽입도 남지 않았다. 승인·취소 사본을 같은 형식으로 저장하고 별도 프로세스로 열었으며 구조는 모두 `AA,AB|BA,BB`였다. 원본, GUI 입력 사본, 업무와 매크로 정의의 SHA-256이 유지됐다. 기존 기록 교체는 이번에 검사하지 않았다.
- **N015 HWP·HWPX.** 단일 직계 본문 사각형을 클릭하고 P로 편집기 소유 속성의 `7200, 3600`을 확인했다. 최초 종료 시 두 프로세스 모두 `N015 rectangle view save: publish kind=PermissionDenied os=Some(5)`를 남겼다. 보기 폴더에는 빈 잠금 파일만 있었으며 스키마 6 JSON이 생성되지 않았다. 동일 업무·파일을 별도 PID로 열고 클릭 없이 P를 눌렀을 때 속성창은 열리지 않았다. 문서 및 업무 SHA-256은 전후 일치했다. 다른 업무 및 교체본은 미실행이다.
- **N016 기존 대조.** 5583959d 설치에서는 누름틀의 읽기 전용·역방향 선택 및 사용자 오류 안내를 확인했고, 게시가 `PermissionDenied os=Some(5)`로 실패해 새 프로세스에서 선택은 복원되지 않았다. 이번에 N016을 재실행하지 않았다. 세 진단은 게시 단계의 Windows 오류 5를 가리킨다. 거부를 유발한 정책이나 권한의 근원은 확인되지 않았다. [기존 N016 근거](nr-26-5583959d-installed-docx-n016.md)

작업트리의 `build/task17/b3d52ebc` 아래 `install-confirmed.ps1`로 설치한 뒤, 별도 빈 프로필에서 `run-n038.ps1 -Format hwp`, `run-n038.ps1 -Format hwpx`, `run-n015.ps1 -Hwp`, `run-n015.ps1`을 각각 실행했다. N038의 승인 프로세스 원시 stderr는 `n038-hwp/source.hwp.7584.stderr.txt`와 `n038-hwpx/source.hwpx.18228.stderr.txt`에 있다. 두 파일 SHA-256은 `9d57b3dd81d92f1606d2c6e3c603e6c69e90640b852fb467231d115b4aa4a36b`이다. N015 로그는 PID별 stdout/stderr, 보기 파일 목록, 문서·업무 지문을 JSON으로 포함한다. 같은 루트의 `n015-final-hwp`, `n015-final-hwpx`에는 속성창 및 재시작 캡처가 있다.

| 로컬 로그 | SHA-256 |
| --- | --- |
| install.log | 0f56f3bc35de55fe9e58645fb4167a2fba69a4dd25b96718293856b449c3301c |
| n038-hwp.log | 709c32b9bc8f2234f4f131575a9e52a928a24ed0f26940af00d58aaa41785ae7 |
| n038-hwpx.log | e3a5fd36926716aeacea6fb26504389305b8334b9ffd57d0851a6b922e795362 |
| n015-hwp.log | 14bd5a1f14d5939977e34041ea16b604f466d7a13270db96049b8bf2890296e6 |
| n015-hwpx.log | 2112b807efa04b12b0c7eed6e1d1379ad4fd6ca2537b2f8ff5ae8c499c88e6f8 |
