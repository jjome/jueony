# NR-12 G046 표 기본 안 여백과 재배치

기준은 `0ea44572`다. 일반 HWPX 본문 표의 셀 한 곳을 선택하면 편집 메뉴 **표 기본 안 여백…**(1583)이 활성화된다. 기존 셀 안 여백과 같은 모달, 네 방향 mm 변환, 편집기·탭·문서 버전·파일·쪽·셀 선택 검사를 사용한다. 좌우 합계가 상속 셀 하나라도 선언 너비를 차지하면 변경을 거절한다. 메뉴 1582는 사용하지 않는다.

고정 엔진의 표 속성 설정이 상속 셀의 유효 내용 폭이 변경된 곳만 줄을 다시 조판한다. 표 기본값을 바꿔도 개별 저장 여백과 그 설정 상태는 그대로다. 래퍼는 설정 전후의 표 모델, 현재 구역의 다른 내용, 다른 구역 및 자원을 비교한다. 변경한 기본 여백과 폭이 달라진 상속 셀의 줄 배치만 허용하며, 동일한 기본값에는 이력을 만들지 않는다. 성공은 Undo 한 건이다.

지원 대상은 G045와 같은 단순 HWPX 본문 격자다. HWP와 병합·중첩·보호·반복 제목행·복합 원본은 기존 경계를 사용한다. 한컴 한글 직접 비교, Agent, 전체 Cargo 및 일반 릴리스는 이번 검증에서 실행하지 않았다.

## 격리 Win32 재현

기존 Rust 1.93.1 Windows GNU와 검증된 고정 엔진 `51a97fdb577378f1`을 사용했다. `build/rhwp-wrap/g046/build.ps1`로 래퍼와 앱을 빌드하며 `relink.ps1`로 같은 바이너리의 새 테스트 소스를 다시 빌드한다. 전용 `LOCALAPPDATA`, `APPDATA`, `TEMP`, `TMP`와 합성 입력을 사용한다.

```powershell
$bin = 'build/rhwp-wrap/g046/editor.exe'
& $bin native_table_default_padding native_hwpx_cell_padding native_table_cell_size_modal native_date_fill_rejections native_table_pagination_menu win32_menu_ids_match three_millimetre_decimals --include-ignored --test-threads=1 --nocapture
```

빌드와 표적 로그는 같은 디렉터리의 `build-initial.log`, `relink.log`, `win32.log`다.

최종 표적은 **7건 통과, 실패 0건**이었다. 14·14·4·2 mm를 적용하자 상속 셀의 글줄 시작 위치와 줄 수가 바뀌었고, 이웃 개별 여백 셀의 가로 시작 위치를 유지했다. 저장·재열기에서 표시 글줄과 위치(0.2 px 이내), 두 셀의 내용·선언 크기·개별 저장 여백·상속 상태를 대조했다. 취소·범위 초과·모달 중 셀 변경은 이력 없이 끝났고, 적용·Undo·Redo는 화면을 재현했다. 합성 HWP에서 메뉴 비활성화 및 HWP/HWPX 원본 바이트 보존, 기존 G045·G121·G123·제목행/쪽 나눔과 메뉴 ID·단위 변환 회귀도 확인했다.
