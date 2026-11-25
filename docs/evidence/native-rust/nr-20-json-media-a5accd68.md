# NR-20 일반 JSON 응답 미디어 유형 검증

기준 `a5accd6818c1192a895b07d2a7edf018080821b1`. G074–G077의 제공자별 모델·헤더 경계와 G131의 기존 구조화 요청 차단 근거를 대조했다. 구조화 응답은 공용 WinHTTP에서 성공 상태의 JSON Content-Type을 검증했지만 일반 텍스트는 같은 검사를 생략했다. 합성 OpenAI HTTP 200 응답에 유효한 JSON 본문과 `text/html` 헤더를 주면 일반 앱에 성공으로 반환됐다.

일반·구조화 경로가 같은 전송 함수를 사용하고 성공 HTTP 응답에서 본문 읽기 전에 JSON 미디어 유형을 확인한다. 매개변수 및 대소문자 변형은 기존 검사에 따라 허용한다. 헤더가 없거나 다른 유형이면 `InvalidResponse`를 반환한다. 인증 및 기타 HTTP 실패의 상태 기반 처리는 유지된다.

Windows GNU의 좁은 오프라인 런타임 하니스를 `build/nr20-json-media/build.ps1`로 빌드했다. 수정 전 `model_runtime::tests::openai_text_requires_json_media_type_on_success`는 종료 101로 오탐을 재현했다. 수정 후 동일 시험은 잘못된 헤더, 누락, 정상 JSON과 HTTP 401 케이스를 통과했다. 네 제공자의 기존 정상 모델·헤더 루프백 4건, 동의·취소 사전 검사 1건까지 총 6건 통과했다. 시험은 `runtime-tests.exe --exact <시험 이름> --include-ignored --test-threads=1`로 명시한 항목만 실행했다. 운영 키·계정·외부망, 전체 앱 빌드·Win32 UI는 미실행이다.
로그 build/nr20-json-media/before.log SHA-256 00c7bc3c68c4e07bda5c4867538f42c0647e22aa178acd286752e9cb6ace20e8. 로그 build/nr20-json-media/after.log SHA-256 f35c0f21915fba817ae37817c010ba121121c9b70f7334102f4ac47f8824d80e.
