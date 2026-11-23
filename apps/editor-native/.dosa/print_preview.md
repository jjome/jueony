# Windows 인쇄 미리보기

이 문서는 [인쇄 미리보기 창](../src/print_preview.rs)의 계약을 기록한다. 호출자는 현재 문서에서 승인한 인쇄용 PDF 바이트와, 그 PDF에 대응하는 0부터 시작하는 원문 쪽 범위를 넘긴다. PDF의 첫 쪽은 범위의 첫 원문 쪽이다. [인쇄용 래스터](print_raster.md) · [인쇄 실행](print_workflow.md)

## 사용 계약과 로컬 IPR

1. `show_print_preview(HWND, Vec<u8>, Range<u32>)`는 현재 프로세스와 UI 스레드의 소유 창을 확인한다. 범위는 비어 있지 않아야 한다. 스탠더드 Win32 모달 대화상자를 열고 현재 원문 쪽 번호와 범위 안의 순번을 표시한다.
2. 기존 WinRT PDF 래스터를 별도 MTA 작업 스레드에서 실행한다. 승인 범위의 끝이 PDF에 있는지 확인하고 현재 쪽을 그린 직후 멈춘다. 현재 한 쪽만 화면에 유지한다. 전환 중에는 이전 비트맵을 놓고 앞뒤 이동을 잠근다. 첫 쪽과 마지막 쪽에서는 각각 범위 밖 버튼을 비활성화한다.
3. 렌더 해상도는 창의 DPI에 맞춰 96–192 DPI를 사용한다. 미리보기 영역 안에 종이 비율을 유지하며 배치하고, 여백은 현재 창 DPI에 맞춰 계산한다. 모니터 DPI가 바뀌면 현재 쪽의 래스터를 갱신한다.
4. 닫기와 Esc로 모달에서 나온다. 렌더가 진행 중이면 소유 창과 독립된 작업이 마무리될 수 있다. 작업 스레드는 창 핸들을 보유하거나 접근하지 않는다. 구현의 작업 범위는 전달된 메모리 PDF와 현재 쪽 비트맵이다.

기본 검증은 실제 WinRT에서 서로 다른 방향과 색을 가진 합성 PDF 두 쪽을 디코딩하고, 쪽 범위와 DPI 배치 및 잘못된 데이터 거절을 확인한다. 상호작용 검증은 자식 프로세스가 소유한 실제 대화상자에서 이전·다음·닫기를 시험한다. 원문 쪽 번호, 두 버튼의 경계와 GDI 비트맵 표시를 확인하며, 대화형 Windows 데스크톱이 필요하다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml `
  --bin jueony-editor-native -- `
  --exact print_preview::tests::owned_preview_navigates_a_real_two_page_pdf `
  --ignored --nocapture
```

**파일 → 인쇄 미리보기**에서 현재 문서 PDF를 메모리로 만들어 이 창을 연다. Windows 앱의 전체 편집기 검사 116개에 두 실제 PDF 쪽의 이전·다음 이동과 창 복귀, 페이지 테두리 DPI 계산을 포함했다. `build/rhwp-wrap/test-editor-print-preview-workflow.log` SHA-256은 `a8fcdf80b9937e59232fda12a6ba19973873a20223b309fb46679b9850513817`다. 물리 프린터와 모니터 사이 DPI 이동은 미검증이다.
