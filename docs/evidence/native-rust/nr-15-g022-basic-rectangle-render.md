# NR-15 G022 직속 사각형 Win32 렌더

기준 `05d11836a4fbdad98ac221ab650f3a27b2c74308`에서 직속 사각형 하나의 원래 구역·문단·컨트롤 주소와 엔진 렌더 노드의 쪽 경계를 함께 투영한다. Direct2D는 기존 쪽 좌표 변환과 뷰포트 클립으로 불투명 단색 채움과 실선을 그리며 선 두께도 배율에 맞춘다.

같은 구역의 직속 사각형이라는 점을 원본 컨트롤과 다시 대조한다. 본문 영역을 벗어나거나 다른 가시 노드와 겹치는 후보, 회전·반전·변환 행렬, 둥근 모서리, 그룹·셀·글상자·캡션, 그라데이션·무늬·이미지·투명도·그림자·복합선은 이 경로에서 제외한다. 용지 기준 개체는 바탕쪽이 아닌 직접 렌더 노드의 주소까지 일치해야 한다.

## 선택 통합 조건

`basic_rectangle`는 렌더 데이터다. 선택에서는 현재 탭·문서 버전·쪽·구역과 실제로 그려진 뷰포트 영역을 함께 검증해야 한다. 지원 밖 개체, 겹침이나 복수 후보, 화면 밖 좌표, 다른 쪽·탭, 기존 PNG·수식·글상자 히트와 충돌하는 입력에는 기존 라우팅을 적용한다. 선만 있는 사각형의 빈 내부를 히트로 삼으면 안 된다. 이번 범위는 렌더이며 클릭 선택·`P` 모달은 후속이다.

## 검증

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`로 빌드했다. 합성 `basic-rectangle.hwpx`는 첫 쪽에 7200×3600 HWPUNIT의 단색 사각형과 본문을 담고, 둘째 쪽에는 텍스트만 둔다. 시험은 양형식으로 인코딩해 원래 소유자와 `(160, 240, 96, 48)` DIP를 확인하고, 실제 HWND의 채움·선·바깥 배경 픽셀을 두 배율에서 검사한다. 쪽 이동으로 이전 도형이 사라지고, 복귀 후 동일 경계가 유지되는 것을 확인했다. 저장한 별도 사본은 같은 형식으로 다시 열렸고 기준 인코딩과 일치했다. 입력 파일 바이트와 편집 상태도 유지됐다.

```powershell
& 'build/rhwp-wrap/nr15-rectangle-05d/harness.exe' --include-ignored --test-threads=1 --nocapture native_basic_rectangle_paints_owner_bounds native_equation_inspector native_selected_png_resize_modal native_selected_png_placement_modal native_selected_textbox_modal native_selected_table_caption_modal
git diff --check
```

격리 Win32 6건 통과. 그룹 내부 글상자의 렌더 데이터 제외와 기존 PNG·수식·글상자·표 캡션 동작을 확인했다. 첫 시험에서 HWP 저장 플래그를 반전으로 오인해 투영이 거절됐다. 실제 반전 필드와 변환 행렬을 검사하도록 고친 뒤 양형식이 통과했다. 복합 스타일 각각의 픽셀 시험, 전체 릴리스 및 한컴 비교는 실행하지 않았다.

로그 `build/rhwp-wrap/nr15-rectangle-05d/win32-final.log`의 SHA-256은 `8d3bbe916e9e4fb9b3a08f285a8caf11cd88ff51f743a851f0a6847d04e88a94`이다.
