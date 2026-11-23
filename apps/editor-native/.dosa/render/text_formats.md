# DirectWrite 글자 형식 캐시

## 자기 계약과 사용 계약

창 렌더러가 같은 DirectWrite 팩터리의 글자 형식을 최대 64개 보유한다. 글꼴군 이름과 현재 확대율을 적용한 DIP 크기의 정확한 `f32` 비트, 굵기, 기울임을 대조한다. 언어는 한국어, 글꼴 폭은 기본값을 사용한다. 자동 줄바꿈은 끈 상태로 유지한다. 글꼴군 이름이 UTF-8 512바이트를 넘으면 그 글꼴군의 형식을 필요할 때 직접 생성한다. 최대 개수에 도달하면 가장 오래 사용하지 않은 형식부터 내보낸다. [구현](../../src/render/text_formats.rs) · [DirectWrite 글자 형식](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritefactory-createtextformat)

실제 문자열, 배치 폭과 높이, 밑줄과 캐럿은 새 레이아웃에서 처리한다. 스크롤은 쪽과 글자 원점을 바꾼다. 확대나 쪽 맞춤 변화로 DIP 크기가 달라지면 해당 형식을 고른다. 같은 DIP 크기로 모니터 배율만 바뀌면 Direct2D가 현재 DPI를 적용한다. Direct2D 대상 재생성도 같은 DirectWrite 팩터리 안에서 글자 형식을 재사용한다. [창 렌더링](../render.md) · [DirectWrite 레이아웃](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritefactory-createtextlayout)

본문이나 조합 글자를 그리는 프레임은 Windows 시스템 글꼴 모음의 현재 개체를 확인한다. Windows 글꼴 캐시 서비스가 새 글꼴 모음을 반환하면 이전 형식을 내보낸다. 조회가 실패하면 DirectWrite의 기본 시스템 글꼴 선택으로 형식을 생성한다. [시스템 글꼴 모음](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritefactory-getsystemfontcollection)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 같은 글자 형식의 반복 생성을 줄인다 | 형식에 영향을 주는 네 값을 대조한다. 맞는 항목을 최근 사용 항목으로 옮기고 새 형식은 상한 안에서 저장한다. | `TextFormats::format` |
| 새로운 글자와 배치를 즉시 적용한다 | 재사용한 형식과 현재 UTF-16 텍스트, 폭과 높이로 새 레이아웃을 만든다. | `TextFormats::layout` |
| 현재 Windows 글꼴 모음으로 유지한다 | 프레임의 시스템 글꼴 모음을 확인해 다른 모음이 오면 글자 형식을 다시 만든다. | `TextFormats::refresh_system_fonts` |

## Windows 검증

숨긴 실제 HWND에서 스크롤 8프레임을 그렸다. DirectWrite 레이아웃 64개를 만들 때 글자 형식을 4개 생성해 60번의 형식 생성을 생략했다. 96에서 144 DPI로 바꿨을 때 같은 형식과 현재 캐럿 위치가 적용됐고 확대율을 바꾸자 새 형식 4개가 생성됐다. 대상 재생성에서 그 형식들을 재사용했다. 같은 형식에서 문자열·폭·높이·밑줄을 따로 적용한 경우와 글꼴군·굵기·기울임·인접한 DIP 값의 정확한 선택을 실제 DirectWrite에서 확인했다.

Windows 전용 HWND의 스크롤 8프레임에서 매번 현재 문자열을 배치한 64회와 새 DirectWrite 형식 4회를 계수했다. 기존 런마다 만드는 경로의 60회 생성을 줄였다. 배율·96→144 DPI·캐럿 기하, 그림·캐럿의 대상 복구 픽셀 일치도 확인했다. Windows 렌더 테스트 11개가 통과한 `build/rhwp-wrap/test-editor-dwrite-cache-windows.log` SHA-256은 `2fb6c8d20735ecc6745a07694c38cc505f4b813822a220ac82fbe1eecb7d359e`다.
