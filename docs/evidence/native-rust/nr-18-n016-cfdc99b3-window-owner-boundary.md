# NR-18 N016 표 셀 누름틀의 창 소유자와 선택 확보 경계

기준 `cfdc99b356d0a8e8d44d525c85e95c62639b433e`, 256패치 엔진 `2d33cc40da36477e`. 기존 경로의 Win32 결과를 소스와 대조했다. 현재 창에서는 셀 누름틀 소유자를 취득할 수 없으므로 셀 내부 방향 선택을 제품에 연결하지 않았다.

- `CellViewFocus`의 단일 셀 블록에는 표 경로와 셀 좌표만 있다. 문단이나 필드 슬롯, 필드 ID는 포함하지 않는다. 이 블록은 정확한 셀이 선택됐다는 증거다. `CellViewResolver`는 필드가 있는 문단의 일반 캐럿을 거절하므로 셀 안의 문단과 텍스트 위치까지 좁힐 수 없다.
- `Jueony::cell_input_field`는 현재 리비전과 정확한 주소·ID를 재검증한다. 창의 블록만으로 그 입력을 얻을 경로는 없다. 인접 셀과 값이 같다는 사실은 소유자 확인에 사용할 수 없다.
- 기존 본문 누름틀 명령은 `Preview::input_field_at_caret → body_insertion`에서 셀 포커스/블록을 거절한다. 방향 있는 범위를 읽는 기존 추적 대화상자는 편집 가능한 컨트롤을 사용한다. 읽기 전용 텍스트 검사 경로는 범위를 반환하지 않는다. 본문 편집 창을 열고 적용 결과만 버리는 방식은 이번 읽기 전용 경계에 맞지 않는다.
- 다음 최소 연결은 실제 현재 셀의 유일한 필드에 대해 슬롯·ID를 반환하는 포커스 경로와, 읽기 전용 추적 컨트롤이다. 창이 닫힐 때 현재 창·문서 리비전·셀·필드 ID·값 일치를 다시 확인해야 한다. 컨트롤의 UTF-16 선택 끝점을 각각 UTF-8 스칼라 경계로 변환하고, 대리쌍 중간과 값 범위 밖의 위치를 거절해야 한다.

## 실행 근거

기존 Win32 실행 파일은 `0691de524733dacdf0ba1558c195007ab36be842` 소스로 빌드했다. SHA-256은 `ece2217288d3657926e1e33187df02ce0523d85a8b140e5f2c6790a1cf93b098`이다. 조회 통합 실행 파일은 `619732dfcdddce0295a48431e2f5c1d8a2d1e587`의 표적 소스로 빌드했다. 이 두 하니스를 재사용했고 지정 최신 기준에서 관련 테스트 소스와 창 진입 조건을 대조했다. 최신 기준의 새 바이너리 링크는 실행하지 않았다.

```powershell
& $windowHarness --exact window::window_input_field_test::cell_input_field_test::native_cell_input_field_boundary_survives_restart --nocapture --test-threads=1
& $windowHarness --exact window::window_input_field_test::native_input_field_selection_survives_restart_in_both_formats --nocapture --test-threads=1
& $readHarness --exact root_cell_input_field_keeps_block_view_boundary_across_processes --nocapture --test-threads=1
```

각 표적 1건 통과. 합성 HWP와 HWPX의 같은 값을 가진 두 셀 각각에서 실제 창의 누름틀 명령이 진입 전에 거절됐고, 기존 리비전과 원본 바이트가 보존됐다. 본문 대조군은 Win32 대화상자에서 취소와 역방향 UTF-16 3→0을 재현하고 UTF-8 7→0으로 대조했다. 별도 조회 프로세스에서 두 양형식의 일반 셀 캐럿 끝점 거절과 일반 블록 복원을 재확인했다. 셀 누름틀 창의 성공적 열기·취소, 대리쌍 중간·오래된 창 소유자 거절, Undo 스택 동등성은 미실행이다.

로그는 `build/nr25/n016-cfdc99b3`의 `win32-0691de52.log`, `body-win32-0691de52.log`, `read-619732df.log`에 있다.
