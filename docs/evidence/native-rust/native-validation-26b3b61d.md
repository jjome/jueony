# 26b3b61d Windows 기본 스위트

정규 키트와 동일한 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, 트리 `2993409c3cdc53db288688ec3f8b48034e69333f`, 전용 ref `codex/jueony-validation-26b3b61d`. 독립 캐시의 소스 변경 경로 243개를 Git 블롭과 확인했다. 공식 엔진 `2d33cc40da36477e` 256패치와 기존 26b3b61d 빌드 캐시를 사용했다. 준비 및 키트 엔진 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다.

Windows GNU `cargo test --release --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu -- --test-threads=1`은 종료 0이었다. Cargo 표준 집계는 실행 타깃 67개와 빈 doc-test에서 통과 640건, 실패 0건, 기본 제외 30건이다. 하위 프로세스의 통과 9건을 포함한 원시 결과 요약 77행의 합계는 통과 649건, 실패 0건, 기본 제외 30건이다. 릴리스 컴파일은 11분 58초였고 새 엔진 코드 생성은 없었다. 빌드 전 가용 물리 메모리는 6,557,968 KiB였다. 기본 제외는 대화형 Windows, 권한·별도 PDF 도구·검증 자료 요구 등을 포함한다.

패키지와 설치 키트의 실행 파일 세 종, package.json, engine-source.json의 지문은 검사 전후 일치했다. 독립 캐시 소스는 원래 기준으로 복원했다. 새 패키징과 설치는 실행하지 않았다.

원시 로그는 `build/rhwp-wrap/validation-26b3b61d/test.log`, SHA-256은 `7e22a0b94d212f77ea464f39282ad1a460480ac7d4d6f0a4cdc846cc0b1137f7`이다. 같은 경로에 종료 코드 및 전후 키트 검증 로그가 있다.
