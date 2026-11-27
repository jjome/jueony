# R04 · 쪽 테두리 정책의 네이티브 공개 타입

기준 `8aeb238af667770508e45f3e3fd18cffcb2103f9`. `PageBorderPages`, `PageBorderInclusion`, `SectionPageBorderPolicy`는 네이티브 문서 모델이 정의한다. 기존 이름·variant·필드와 `Clone`, `Copy`, `Debug`, `PartialEq`, `Eq`를 유지했다. 이전 타입에는 `Default`나 Serde 구현이 없었다. 네이티브 조회·설정 어댑터에서만 양방향으로 변환하며 both/odd/even의 매핑과 기존 오류 변환을 유지한다.

기존 파일 표적은 HWP/HWPX의 설정·동형식 재열기, 이웃 구역·배경·줄 번호 보존과 문서 개정을 검사한다. 기존 Win32 표적은 정규 메뉴의 적용과 취소를 대조한다. `git diff --check`를 통과했다. Cargo·링크·HWND와 upstream 수정은 수행하지 않았다.

```powershell
& $fileTestExe --exact page_border_policy_round_trips_without_changing_background_or_line_numbers --nocapture
& $windowTestExe --exact window::window_page_border_policy::tests::native_page_border_policy_menu_applies_and_cancels --include-ignored --test-threads=1 --nocapture
```

파일 타깃은 `native_page_border_policy`, Win32 표적은 `native-isolated-desktop-tests`다.
