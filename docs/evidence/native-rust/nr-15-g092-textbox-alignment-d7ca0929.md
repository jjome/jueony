# NR-15 G022 / G092 글상자 배치와 저장 검증

기준 `d7ca0929a174fa4b85bf791007d73a9e5150e1c8`에서 테스트와 합성 자료만 추가했다.

| 항목 | 결과 |
| --- | --- |
| 위·가운데·아래 | 엔진 setter의 정렬 3종을 HWP/HWPX로 각각 저장하고 저장 사본을 재열었다. LIST_HEADER 모델의 비트 5–6은 각각 0·1·2이며 속성 읽기는 모두 `known=true`다. 본문과 보조 평면 문자가 들어간 글상자 원문을 보존했다. |
| 예약값 HWP | 비트 16과 예약 정렬 3을 함께 넣은 합성 입력을 같은 형식으로 저장·재열기했다. raw `0x10060`과 `known=false`가 보존됐다. |
| 예약값 교차 인코딩 | 현재 `rhwp-wrap`의 HWP→HWPX 인코딩은 이 입력을 허용했다. 사본을 다시 열면 `0x0`, Top, `known=true`로 바뀐다. 이전 G092 기록의 변환 거절 기준과 다르다. 이 회차는 재현 근거 범위이며 제품의 변환 경로는 수정하지 않았다. GUI 파일 변환의 추가 보호 여부는 실행하지 않았다. |
| 실제 Win32 | 합성 문서의 볼 수 있는 직속 글상자 세 개에서 상자 상단부터 텍스트까지 약 3.77, 33.33, 62.89 DIP를 두 형식에서 확인했다. 별도 같은 형식 사본 재열기 뒤 글상자 경계와 인접 본문, 실제 HWND 문자 픽셀 및 입력 파일 바이트가 유지됐다. |

## 코드상 개체 범위

- `rhwp/objects.rs`의 래퍼 인벤토리는 그룹·일반 도형·차트·OLE도 분류하고 주소, 크기, 오프셋을 읽는다.
- `collect_preview`와 `Preview::begin_text_drag`의 Win32 개체 경로는 지원되는 PNG, 본문 직속 사각형 글상자, 본문 직속 수식과 좁은 단일 기본 사각형에 있다. 수식·사각형 `P`는 읽기 전용이며, 글상자 `P`는 마지막 문단 텍스트 편집을 연다. 글상자 정렬 setter는 엔진에 있고 현재 Win32 `P`에 정렬 변경 UI는 없다.
- 그룹·중첩 글상자, 회전·복합 스타일 도형, 차트·OLE의 일반 Win32 선택·속성·편집 포트는 이 경로에서 지원하지 않는다.

## 재현

Windows GNU Rust 1.93.1 및 검증된 준비 엔진 `51a97fdb577378f1`을 사용했다.

```powershell
$o = 'build/rhwp-wrap/nr15-g092-d7'
& "$o/wrapper-tests.exe" --test-threads=1 --nocapture textbox_vertical_alignment_bits_survive_native_save
& "$o/harness.exe" --include-ignored --test-threads=1 --nocapture native_textbox_alignment_pixels_survive_same_format_save native_selected_textbox_modal native_basic_rectangle_paints_owner_bounds native_overlapped_rectangle_yields_to_existing_objects native_equation_inspector native_selected_png_resize_modal native_selected_png_placement_modal
git diff --check
```

래퍼 1건, 격리 Win32 7건 통과. G022 기존 글상자·PNG·수식 키와 사각형 선택·겹침·픽셀 회귀를 포함한다. 래퍼 시험은 같은 형식 보존을 단언하고 예약값의 교차 변환 결과를 진단 로그에 출력한다.

| 로그 | SHA-256 |
| --- | --- |
| `build/rhwp-wrap/nr15-g092-d7/wrapper-verified.log` | `f048e2eb7dadaeaa88df4e67aa765f194721936ccd14f1786a33b157a76d6903` |
| `build/rhwp-wrap/nr15-g092-d7/win32.log` | `1bb92b53b69e39cab6fd06fffb72770467e3bb132c808e67a2223d32916d7546` |
