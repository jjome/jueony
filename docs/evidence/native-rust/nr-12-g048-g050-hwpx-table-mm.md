# NR-12 G048·G050 HWPX 열 너비와 행 높이(mm)

기준은 `7c1d2ea0`이다. 기존 G123 **표·셀 크기 (열 너비·행 높이)…** 메뉴와 버전이 있는 단일 편집 포트에 회귀 검사를 추가했다. 일반 HWPX 본문 표의 선택 열과 행에 적용하며 기존 메뉴와 구현을 사용한다.

같은 2×2 HWPX 픽스처를 각 축 사례마다 다시 연다. [G050의 기존 범위](../../95-agent-row-heights.md)에 맞춰 픽스처의 표 공통 높이를 저장된 두 행의 합과 같게 설정한다. 다른 축은 모달의 기존 세 자리 표시값으로 유지한다. 열 40.125 mm의 모델값 11374 HWPUNIT, 행 40 mm의 11339 HWPUNIT, 행 31.125 mm의 8823 HWPUNIT를 별도 사본 재열기에서 독립적으로 검사한다. 값은 1인치 = 25.4 mm = 7200 HWPUNIT를 기준으로 반올림한다. 렌더링의 셀 사각형을 비교하며 DIP는 96/7200 비율을 사용한다.

원래 생성된 2×2 표에는 공통 높이 여유분이 있었다. 40 mm 입력 후 모델은 11339 HWPUNIT(151.187 DIP)였고 화면과 재열기는 모두 163.166 DIP였다. 기존 G123은 여러 행의 공통 높이 여유분을 보존한다. 이 사례는 G050 정확 높이의 검증 범위에서 제외했고, 기존 제품 동작은 그대로 뒀다. 최초 실측은 `win32-generated-slack.log`에 있다.

일치하는 높이 픽스처에서도 변경하지 않은 이웃 행의 자연 높이는 선언값 3.760 DIP보다 큰 17.093 DIP였다. 변경한 축은 입력 모델값과 대조하고, 나머지 축과 이웃 행·열은 편집 전 실제 표시 크기와 각자의 저장값을 독립적으로 대조한다. 최초 이웃 행 관찰은 `win32-inactive-row.log`에 있다.

## 격리 Windows 재현

Rust 1.93.1 Windows GNU와 검증된 고정 엔진 `51a97fdb577378f1`을 사용했다. `build/rhwp-wrap/g048-g050/build.ps1`로 테스트 바이너리를 만들고 합성 HWPX, 전용 테스트 프로필과 비활성 Win32 데스크톱에서 실행한다.

```powershell
$bin = 'build/rhwp-wrap/g048-g050/editor.exe'
& $bin native_hwpx_table_size_axes native_table_cell_size_modal native_table_default_padding native_hwpx_cell_padding three_millimetre_decimals win32_menu_ids_match --include-ignored --test-threads=1 --nocapture
```

로그는 같은 디렉터리의 `build.log`, `relink.log`, `win32.log`다. 복합·중첩 표 편집, 독립 한컴 한글, 전체 Cargo, 일반 릴리스는 이번 범위에서 실행하지 않았다.

최종 격리 Win32는 **6건 통과, 실패 0건**이다. 열과 행을 각각 편집했을 때 해당 열·행의 재열기 셀 크기가 모델 환산값과 0.05 DIP 안에서 일치했다. 화면과 재열기 사각형, 이웃 셀 크기·본문, 원본 파일 바이트도 대조했다. 누락·초과 소수·음수·0·용지 범위 초과를 확인했고, 병합 표의 일반 셀에서도 메뉴가 비활성화되고 직접 명령과 Undo가 문서를 바꾸지 않았다. 정상 편집은 한 번의 Undo/Redo로 왕복했다. 기존 G123의 40 mm 너비 및 두 형식 회귀도 통과했다.
