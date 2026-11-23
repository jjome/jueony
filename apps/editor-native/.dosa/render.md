# Direct2D 창 렌더링

## 자기 계약과 사용 계약

렌더러는 창의 픽셀 크기와 DPI, 보기 값, 현재 표시하는 쪽의 배치 자료를 받는다. Direct2D의 창 대상과 브러시를 재사용하며 본문과 상태 표시줄을 DirectWrite로 그린다. 상태 표시줄에는 검색과 교체 결과처럼 현재 프레임이 제공하는 문자열을 표시한다. 본문 런의 글꼴군, 크기, 굵기, 기울임은 DirectWrite에서 적용한다. 각 런의 시작 위치와 기준선, 본문 캐럿 위치는 엔진 좌표를 사용한다. 표는 외곽 위치를 사용한다. 실제 글리프 배치와 표의 셀 표현은 문서 비교 시 검증한다. [렌더러](../src/render.rs) · [DirectWrite 글자 형식](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritefactory-createtextformat)

같은 쪽을 스크롤할 때 본문과 조합 글자의 DirectWrite 글자 형식을 재사용한다. 글자 형식은 창 렌더러에 귀속되고 글자 배치와 캐럿 좌표는 현재 프레임에서 계산한다. [글자 형식 캐시](render/text_formats.md)

현재 페이지에 속하는 엔진 캐럿을 표시한다. 문단 끝의 한 줄 조합은 같은 캐럿에 밑줄이 있는 임시 글자로 표시한다. 임시 글자의 위치는 DirectWrite 적중 검사로 측정한다. 다음 줄로 이어지는 조합과 본문 중간에 삽입하는 조합의 미리보기는 후속 작업이다.

같은 줄에서 선택한 범위는 엔진이 계산한 두 캐럿 사이를 칠한다. 영역 좌우의 순서는 선택 방향과 별도로 계산한다. TSF로 넘기는 위치에는 화면에 표시된 범위의 두 끝점이 포함된다. [본문 선택](selection.md)

표시하는 쪽에 투영된 PNG 그림은 쪽 기준 배치 좌표에 보기 배율을 적용해 표시한다. 그림의 표시 여부는 창 상단에서 상태 표시줄 상단까지의 본문 영역과 대조한다. 그리기는 종이 테두리에서 잘리고 본문 선택·글자·캐럿은 그림 위에 그린다. 이미지 검사와 비트맵 생성·캐시는 렌더 대상에 귀속된다. [PNG 비트맵](render/picture.md)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 창 상태에 맞는 대상을 사용한다 | 첫 표시 때 대상을 생성한다. 픽셀 크기와 DPI가 달라진 경우에만 대상을 조정한다. | `Renderer::draw_once`, `Surface::resize` |
| 현재 문서 쪽을 표시한다 | DIP 보기 크기로 쪽 좌표를 계산한다. 본문·표·PNG 그림을 쪽 배율로 변환해 종이, 포커스 테두리, 배율과 함께 표시한다. | `Surface::paint`, `TextSpan::new`, `PictureCache::prepare` |
| 본문 런의 글자 모양을 표시한다 | 엔진이 제공한 글꼴군, 적용 크기, 굵기와 기울임에 맞는 글자 형식으로 DirectWrite 레이아웃을 만든다. 글자 기준선을 엔진이 지정한 쪽 기준선에 맞춘다. | `TextSpan::with_formats`, `TextFormats::layout` |
| 표시된 캐럿 위치를 넘긴다 | 엔진에서 받은 쪽·좌표를 현재 배율에 맞춘다. 조합 글자의 UTF-16 경계는 DirectWrite 레이아웃에서 얻는다. 표시 영역 밖의 쪽 위치는 제외한다. | `page_body_caret`, `CompositionLayout`, `composition_hit` |
| 대상 손실에서 회복한다 | `D2DERR_RECREATE_TARGET`을 받으면 대상·브러시·비트맵을 새로 만들고 한 번 다시 그린다. 재시도 실패는 창 소유자에게 전달한다. | `Renderer::draw` |

[보기 모델](page.md) · [Direct2D 시작하기](https://learn.microsoft.com/en-us/windows/win32/direct2d/getting-started-with-direct2d)

일반 단일 밑줄은 UTF-16 길이를 가진 런 전체의 DirectWrite 장식으로 전달한다. 다른 밑줄 유형도 문서 속성으로 반환하며, 화면의 일반 단일 밑줄로 그리지는 않는다.

## Windows 대상 복구 검증

`native-isolated-desktop-tests` 시험은 화면을 전환하지 않는 전용 Windows 데스크톱에서 실제 HWND와 Direct2D 창 대상을 만든다. 시험은 GDI 호환 대상에서 그린 픽셀을 읽고, 성공한 네이티브 그리기 직후 `D2DERR_RECREATE_TARGET`을 한 번 주입한다. 새 대상의 네이티브 태그와 같은 크기·DPI를 확인하고, 115% 확대와 스크롤이 적용된 실제 합성 문서의 본문·PNG·캐럿 픽셀과 캐럿 좌표를 전후로 비교한다. GPU나 모니터의 실제 장치 손실 재현은 별도 검증 범위다. [회귀 테스트](../src/render/target_loss_test.rs) · [Direct2D 대상의 픽셀 조회](https://learn.microsoft.com/en-us/windows/win32/api/d2d1/nf-d2d1-id2d1gdiinteroprendertarget-getdc)
