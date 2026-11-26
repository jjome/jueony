# NR-12 G098 3×2 역삭제 Win32 수동 메뉴

래퍼 `cc737c07a18a5166547dbceab6b6cfbc4419bcd6` / [래퍼 검증](nr-12-g098-exact-vertical-reverse-2b632e715.md), 시작 근거 `e589bc38a402eb83efb4c1ddcf3a0e71b6f349d9`, ref `refs/heads/codex/n007-g098-reverse-2b632e715`.

기존 `native_g098_vertical_rows_dispatch_and_round_trip`의 합성 HWP·HWPX에서 실제 HWND 셀 클릭과 위에 넣기 명령으로 1842와 같은 3×2 표를 만든다. 그 파일을 저장·재열고 위·아래 오른쪽 행의 삭제 불가와 편집·Undo 무변경을 확인한다. 가운데 오른쪽 셀만 클릭해 기존 행 삭제 메뉴를 실행한다. 원래 2×2의 표 프레임·독립 셀·병합 셀과 모든 텍스트 런을 대조한 뒤 Ctrl+Z/Ctrl+Y 및 새 동형식 사본을 확인한다. 보호된 왼쪽 병합 이웃을 넣은 별도 입력은 메뉴가 비활성이고 직접 명령·Undo에도 개정과 원본 바이트가 유지되어야 한다.

재현은 전용 작업트리 `build/g098-reverse-win32/{build,run}.ps1`을 사용한다. 고정 256패치 엔진 및 오프라인 GNU 캐시로 순차 빌드하며 릴리스 `release-b52b40691` receipt 뒤 가용 3.8GiB 이상에서 링크한다. 실행은 별도 Win32 데스크톱과 폐기 프로필에서 `--nocapture --test-threads=1 --include-ignored` 옵션으로 수행한다. 기존 비병합 행·열 삭제 표적도 같은 바이너리에서 실행한다. 1846·실제 공급자와 독립 한글 앱은 이 단계의 범위 밖이다.

## 실행 결과

Win32 검수 구현 `45f31201d9f4b9875635902925b88204e17c20d9`. 릴리스 receipt SHA-256 `f7e80d460cc504b160a4087fb285753ca0e6846b4b6e17ed730b6081f8037d3e`. 메모리 게이트에서 여러 차례 대기했다. 첫 컴파일의 시험 전용 loopback 기능 누락은 로컬 스크립트에서 보정했다. 최종 링크는 가용 4,212,187,136바이트에서 한 잡으로 시작해 종료 0이었다.

HWP·HWPX 모두 실제 HWND 역삭제, 위·아래 오른쪽 행 거절, 보호된 왼쪽 이웃 거절, 이웃 글자·셀·표 배치, 동형식 재열기, 한 Undo/Redo와 원본 바이트 보존을 확인했다. 기존 비병합 행·열 삭제 표적도 통과했다.

| 산출물 | SHA-256 |
| --- | --- |
| awaited-link.log | `22626904de6d38cfae273d8a60e64db33307df8cf6a3c21a83a9070f0cea183e` |
| g098-reverse.exe | `493c9f5b38da5573885e9d34ec0e07078f308377af75f47b0262ebdaf946ee70` |
| native_g098_vertical_rows_dispatch_and_round_trip.log | `b760e51350c8488df42e5afb9127356213e42adc428e53fa6e470acfecac4dca` |
| native_delete_table_strips_preserves_survivors_and_history_in_both_formats.log | `750bffaac05bf4912b657eb5d833941738e72bef3837b895ba5f907ae20bb384` |
