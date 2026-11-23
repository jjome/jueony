# Direct2D 창 렌더링

## 자기 계약과 사용 계약

렌더러는 창의 픽셀 크기와 DPI, 보기 값, 문서 첫 쪽의 배치 자료를 받는다. Direct2D의 창 대상과 브러시를 재사용하며 본문과 상태 표시줄을 DirectWrite로 그린다. 본문은 엔진에서 계산한 런의 시작 위치와 기준선, 글꼴 정보를 사용하고, 표는 외곽 위치를 사용한다. 실제 글리프 배치와 표의 셀 표현은 문서 비교 시 검증한다. [렌더러](../src/render.rs)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 창 상태에 맞는 대상을 사용한다 | 첫 표시 때 대상을 생성한다. 픽셀 크기와 DPI가 달라진 경우에만 대상을 조정한다. | `Renderer::draw_once`, `Surface::resize` |
| 문서 첫 쪽을 표시한다 | DIP 보기 크기로 쪽 좌표를 계산한다. 본문·표를 쪽 배율로 변환해 종이, 포커스 테두리, 배율과 함께 표시한다. | `Surface::paint`, `TextSpan::new` |
| 대상 손실에서 회복한다 | `D2DERR_RECREATE_TARGET`을 받으면 대상과 브러시를 새로 만들고 한 번 다시 그린다. 재시도 실패는 창 소유자에게 전달한다. | `Renderer::draw` |

[보기 모델](page.md) · [Direct2D 시작하기](https://learn.microsoft.com/en-us/windows/win32/direct2d/getting-started-with-direct2d)
