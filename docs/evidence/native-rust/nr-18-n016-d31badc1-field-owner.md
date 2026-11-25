# N016 단일 본문 누름틀의 저장된 소유자

기준 `d31badc1dc4b18756b04ff208b30105a89ffd842`, 고정 엔진 `14adbbf83c779371`의 255개 패치. 기존 격리 재시작 하니스의 HWP·HWPX를 일반 파일 열기로 재열고 실제 Win32 모달에서 역방향 선택을 확인한다. 같은 업무·경로의 기존 보기 저장소에서 기록을 읽어 본문 필드 주소와 UTF-8 방향 범위 `(7, 0)`를 확인한다. 파일 지문과 값은 유지하면서 컨트롤 주소만 다른 후보는 복원되지 않아야 한다.

기존 재시작 검사의 공백 값은 저장된 범위를 제공하지 않으며 모달은 기본 위치로 열린다. 별도 기존 캡션 회귀는 같은 값의 표 캡션과 두 소유 주소, 범위 누출 방지, Undo 및 재열기를 검사한다. 제품 UI와 저장 포맷에는 변경을 가하지 않았다.

```powershell
& $testExe --exact window::window_input_field_test::native_input_field_selection_survives_restart_in_both_formats --nocapture --test-threads=1
& $testExe --exact window::window_input_field_test::cell_input_field_test::native_caption_input_field_boundary_survives_restart --nocapture --test-threads=1
```

255개 패치의 해시를 대조하고 기존 캐시로 Rust 1.93.1 GNU 표적을 빌드했다. 마지막 빌드 전 가용 메모리는 5,540,347,904바이트였다. 하니스 SHA-256 `5d5a80dd7656f97694787f813809a983ad037737f9abff264f4d1771c9b31eca`에서 양형식 재시작과 캡션 회귀가 각각 3.57초와 3.14초에 통과했다. 실제 사용자 프로필은 사용하지 않았다.
