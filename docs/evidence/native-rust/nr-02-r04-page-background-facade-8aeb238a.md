# R04 · 쪽 배경의 네이티브 공개 타입

기준 `8aeb238af667770508e45f3e3fd18cffcb2103f9`. `BackgroundParity`, `PageGradient`, `PageGradientPaint`, `PagePngBackground`의 소유권을 네이티브 문서 모델로 옮겼다. 기존 변형·필드·도출 trait를 유지한다. 공개 투영의 `bounds`와 `clip`은 기존 네이티브 DIP `PageRect`를 사용한다.

문서 어댑터에서 짝수·홀수와 그라데이션을 변환하고, 쪽 투영에서 좌표, RGB 색상 정지점과 PNG 바이트를 그대로 전달한다. PNG 벡터는 복제하지 않고 네이티브 쪽 결과로 옮긴다. HWP의 저장 색상 채널 순서, 그림 소스 검증 및 인코딩은 기존 래퍼가 맡는다. 기존 기본값·페이지 선택·클리핑과 렌더러의 DPI 변환은 그대로다.

```powershell
& $gradientFileExe --exact two_color_page_background_round_trips_in_each_format --nocapture
& $pngFileExe --exact versioned_png_background_protects_source_and_undoes_in_both_formats --nocapture
& $windowTestExe --exact window::window_page_gradient::tests::native_two_color_background_menu_renders_and_reopens --include-ignored --test-threads=1 --nocapture
& $windowTestExe --exact window::window_page_background_png::tests::native_first_page_png_background_approval_repaints_and_reopens --include-ignored --test-threads=1 --nocapture
```

파일 타깃은 각각 `native_page_gradient`, `native_page_background_png`이며 Win32 검사는 `native-isolated-desktop-tests`를 사용한다. `git diff --check`는 통과했다. 새 Cargo·링크·HWND는 실행하지 않았으며, 쪽 테두리 준비 ref와 upstream은 그대로다.
