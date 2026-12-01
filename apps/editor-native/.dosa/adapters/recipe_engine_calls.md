# 레시피 확장 편집의 래퍼 호출

이 문서는 `apps/editor-native/src/adapters/recipe_engine_calls.rs`와 대응한다. NR-23 레시피 확장의 사각형 채우기와 인라인 그림 편집이 편집 서비스(`domain/services/recipe_extension_edits.rs`)에서 직접 만들던 래퍼 주소·위치·그림 형식과 오류 번역을 문서 엔진 어댑터로 옮겼다. [어댑터 뒤로 옮긴 래퍼 호출](engine_calls.md) · [문서 엔진 어댑터](rhwp_wrap.md)

## 자기 계약과 사용 계약

- 진입점은 Jueony 값(개체 주소, 문단, 위치, `PageLength`, `DocumentFormat`)을 받고 `DocumentError`를 돌려준다. 편집 서비스는 확인·이력·게시 순서만 맡고 래퍼 타입 이름을 쓰지 않는다.
- 사각형 채우기 오류는 공용 `edit_error`, 그림 오류는 공용 `picture_error`로 번역한다. 그림 크기 측정은 읽기만 하므로 한도 초과는 `ImageLimit`, 읽을 수 없는 그림은 `InvalidImage`, 나머지는 `Unsupported`다.
- `Jueony::inline_picture_pixels`도 이 측정을 쓴다.

## 로컬 IPR

1. Jueony 주소를 래퍼 주소로 바꾼다.
2. 래퍼를 부르고 결과를 Jueony 값으로 바꾼다.
3. 오류는 어댑터의 공용 번역을 거친다.

시험은 형식·확장자·측정 오류 번역과, 잘못된 입력(그림이 아닌 바이트, 없는 문단·그림, 잘못된 위치)이 Jueony 오류로 거절되는지를 본다.
