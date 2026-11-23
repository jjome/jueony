# 인쇄용 PDF 래스터 변환

이 문서는 [인쇄용 래스터 변환 코드](../src/print_raster.rs)에 대응한다. 이미 생성된 PDF의 선택한 쪽을 Windows PDF 렌더러로 변환해 인쇄 어댑터에 전달한다.

## 자기 계약과 사용 계약

- `render_pages`는 인쇄 작업 스레드에서 PDF 바이트, 0부터 시작하는 반열린 쪽 범위, 해상도, 쪽 소비 함수를 받는다. 범위 순서대로 한 쪽씩 전달한다. 입력 범위와 픽셀 버퍼를 확인하고 쪽당 버퍼 상한은 256 MiB로 둔다. 소비 함수의 `Break`는 다음 쪽을 시작하기 전에 취소로 반환한다.
- 결과는 실제 쪽 번호, 원본 DIP 치수, 픽셀 너비·높이와 행 간격, 위쪽부터 정렬된 BGRX 바이트다. 배경은 흰색이고 화면 대비 설정에서 독립적으로 렌더링한다. 소비 함수 완료와 프린터 처리 완료는 별도의 계약이다.

## 로컬 IPR

1. 작업 스레드에서 Windows Runtime MTA를 열고 PDF 바이트를 메모리 스트림으로 읽힌다.
2. 선택 쪽의 물리 치수에서 DPI에 맞는 픽셀 크기를 구한 뒤 Windows PDF 렌더러로 래스터화한다. 페이지 이미지를 색 관리된 BGRX로 디코딩하고 치수와 길이를 확인한다.
3. 한 쪽을 전달한 뒤 다음 쪽으로 넘어간다. 변환이 끝나면 Windows Runtime을 해제한다.

[Windows PDF 렌더링](https://learn.microsoft.com/en-us/uwp/api/windows.data.pdf.pdfpagerenderoptions?view=winrt-26100) · [픽셀 디코딩](https://learn.microsoft.com/en-us/uwp/api/windows.graphics.imaging.bitmapdecoder.getpixeldataasync) · [Windows Runtime 작업 스레드](https://learn.microsoft.com/en-us/windows/win32/api/roapi/nf-roapi-roinitialize)
