# NR-18/26 N016 정규 설치본 보기 게시 진단

점검 main `75ed6bf8a0a8f05950a88766038b5b03b2b2b88f`, 정규 제품 `712b82875b039322459a7eabfe493806d9dd3b45`, 엔진 `2d33cc40da36477e` 256패치. 작업 01의 소스 아카이브 SHA-256 `0f74aebc03e2cde9e158e6b7aebf0975f352a4ab952f06d6ed3c6a527041f3ac`, 매니페스트 `307e7f190e5b3961705bb2e17c8c0ba0bae457381ca097ed4f3ae7b6aa630918`, GUI `bf9e508bf6fd4af59be2a14020906fa4d060bc372412b4857a00446be978cc7f`. 키트 영수증과 검사·빌드·패키지 종료 코드 0을 확인했다.

기존 하니스의 새 폐기 Known Folder 가드와 실제 창 검사를 유지했다. `Invoke-InstalledN016StderrProbe.ps1 -Harness <고정 소스의 Test-InstalledN016CellField.ps1> -SourceRoot <712b8287 고정 소스> -Kit <공식 offline-kit> -ScratchDirectory <새 경로>`로 실행했다. 어댑터는 편집기 자식의 stdout·stderr를 비동기로 읽어 PID와 형식별로 남긴다.

두 형식 모두 편집기가 소유한 읽기 전용 `가😀나` 창에서 역방향 `3→0`을 확인했다. 새 프로세스의 같은 셀은 `[1,1]`로 열렸고 선택 레코드가 생성되지 않았다. 원본 해시는 유지됐고 편집기 네 개의 종료 코드는 모두 0이다. 복원 단언을 포함한 하니스는 종료 코드 1이다.

네 프로세스의 stderr에서 모두 `N016 cell input field view save: publish kind=PermissionDenied os=Some(5)`를 읽었다. `load` 오류 행은 없었다. 이전 합성 MoveFileExW 대조와 별개로 실제 제품의 최종 게시 단계에서 Win32 5를 확인했다. 권한 거절을 일으킨 OS 정책이나 ACL 구성은 조사하거나 변경하지 않았다.

로그는 `build/task17/712b8287/diagnostic.log`(SHA-256 `593b708e1d0a39801fcc50fd843a99f6383ea8c5ce9af7c03e37bc7b4bcbbe92`)와 `diagnostic/case/result.json`(`ddfa8c91eec8fd10eb3cc1c46e20690de2fae42e35acb3dc2cf426e546fed3b4`)이다. 같은 case 폴더에서 HWPX PID 7928·2832, HWP PID 20216·19060의 `field-*.stderr.log`를 확인할 수 있다. 실제 사용자 프로필, 제품, 공용 main·진행표·원격 변경은 없었다.
