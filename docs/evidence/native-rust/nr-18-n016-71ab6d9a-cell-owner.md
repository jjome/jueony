# N016 깊이 1 셀의 일반 재열기와 누름틀 경계

기준 `71ab6d9a95cabef37ec7804668428fae79d6892c`, 공식 엔진 `2d33cc40da36477e` 256패치. 기존 HWP·HWPX 합성 파일의 같은 값을 가진 두 루트 표 셀을 클릭해 일반 셀 블록이 각각 정확한 소유 경로·열·파일 지문으로 캡처되는지 비교한다. 다른 셀의 블록과 구분하고, 같은 길이의 다른 문서 값 변경은 이전 지문을 거절한다. 별도 프로세스에서 일반 파일 열기를 하면 기존 저장소의 마지막 셀 블록이 정확히 그 열을 가리켜야 한다. 본문 누름틀은 역방향 범위, 본문 각주는 별도 캐럿을 유지한다.

셀의 일반 블록은 현재 지원되는 복원 단위다. 셀 내부 누름틀 값·방향 선택은 미지원이다. 값 있는 셀과 빈 값 셀에서 본문 누름틀을 이전 캐럿으로 열 수 없음을 확인하도록 검사를 추가했다. 기존 깊이 2 및 캡션 표적도 사용한다.

```powershell
$base = 'window::window_input_field_test::cell_input_field_test'
& $testExe --exact "${base}::native_cell_input_field_boundary_survives_restart" --nocapture --test-threads=1
& $testExe --exact "${base}::native_deep_input_field_boundary_survives_restart" --nocapture --test-threads=1
& $testExe --exact "${base}::native_caption_input_field_boundary_survives_restart" --nocapture --test-threads=1
```

256개 패치 해시와 기존 엔진 아카이브 SHA-256 `4e551c6ae8ba8805064a74eab8f8f3729eb3e00d999d15b7e5d794857b2cf406`을 대조하고 현재 래퍼를 빌드했다. 다음 단계의 가용 물리 메모리는 2,048,061,440바이트였고 재확인에서는 1,073,840,128바이트였다. 2GiB 기준에 따라 앱 하니스 빌드·링크와 위 Win32 실행을 보류했다.

## `0691de52` 단일 표적 재시도

기존 256패치 엔진 캐시와 전용 출력 경로를 재사용했다. 앱 라이브러리 산출물은 생성됐다. 테스트 하니스 시작 직전 가용 물리 메모리가 1,899,171,840바이트여서 2GiB 조건에 따라 종료 코드 23으로 중단했다. 테스트 실행 파일은 생성되지 않았고 Win32 재열기는 미실행이다. 다시 실행할 때는 위 첫 번째 명령만 사용한다. 확인 범위는 HWP/HWPX의 깊이 1 일반 셀 블록으로 한정한다. 셀 내부 누름틀 방향 복원은 미지원이다.
