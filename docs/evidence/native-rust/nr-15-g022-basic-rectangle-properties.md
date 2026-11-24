# NR-15 G022 직속 사각형 선택과 P 속성

기준 `35045e6c4fad7d21a5883cfaa24563507a9c2a87`에서 Direct2D가 그리는 `PageBasicRectangle`과 같은 본문 소유자, 쪽 경계, 채움과 선 두께로 클릭을 판정한다. 채움이나 실선이 있는 부분에만 반응한다. 선만 그린 사각형의 빈 내부는 본문 입력 경로에 남는다. PNG·수식·글상자의 기존 히트와 단축키가 우선한다. 겹침·그룹·숨김·회전·복합 스타일 등은 기준 렌더 투영에서 제외된다.

선택할 때 문서 버전·쪽과 렌더 항목을 함께 캡처한다. `P` 실행 단계에서 전체 렌더 항목과 소유자가 동일하고 원래 클릭한 쪽 좌표가 현재 문서 뷰포트에 보이는지 다시 검사한다. 탭을 떠나거나 쪽을 이동하면 선택을 지운다. 본문 범위·TSF 조합·포커스에는 기존 키 보호 조건을 적용한다. **선택 사각형 정보**는 경계의 X·Y·너비·높이를 DIP로 보여 주는 읽기 전용 모달이다.

## 검증

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`로 하니스를 빌드해 격리 Win32에서 실행했다.

```powershell
& 'build/rhwp-wrap/nr15-rectangle-properties/harness.exe' --include-ignored --test-threads=1 --nocapture native_basic_rectangle_paints_owner_bounds basic_rectangle_stroke_does_not_capture_empty_interior native_equation_inspector native_selected_png_resize_modal native_selected_png_placement_modal native_selected_textbox_modal
git diff --check
```

6건 통과. 양형식에서 실제 HWND의 두 배율 픽셀과 클릭한 소유자, 읽기 전용 모달·취소·창 포커스 복귀, 본문 스냅샷과 Undo 이력 불변, 스크롤로 클릭점이 가려졌을 때의 거절, 탭·쪽·새 문서 전환, 일반 `p` 입력과 TSF 조합 보호를 확인했다. 같은 형식 사본의 재열기가 통과했고 원본 파일 바이트가 유지됐다. 그룹 내부 글상자 거절과 PNG·수식·직속 글상자 회귀도 통과했다. 빈 실선 내부는 표적 단위 시험으로 검증했다.

최종 로그 `build/rhwp-wrap/nr15-rectangle-properties/win32-verified.log`의 SHA-256은 `ae8af76440a03f29d07d5a656181450ed0ee8fa6af1012ee05ae11dd6afa1395`다. 초기 시험에서 사각형 소유 문단에 문자 삽입으로 버전 변경을 강제하려다 거절됐다. 새 문서 전환으로 검증을 수정했다. 연속 실행에서 첫 시험 창이 남긴 종료 메시지는 창을 닫은 뒤 제거해 HWPX 모달을 정상 실행했다. 겹침·복합 스타일별 실제 HWND 음성 시험, 물리 IME, 전체 릴리스는 미실행이다.
