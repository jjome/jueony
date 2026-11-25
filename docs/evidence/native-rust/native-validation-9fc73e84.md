# 9fc73e84 Windows 릴리스 전체 타깃과 기본 스위트

제품 `9fc73e84da9c8c72ef1b14b64633f9ba046b40b8`, 트리 `84e564d00e1be7907cc95a72ac2a72825ba8351e`, 로컬 ref `codex/jueony-validation-9fc73e84`.

독립 27e4b1bc 소스 경로에 변경을 적용하고 Git 텍스트 정규화를 거쳐 변경 경로 55개를 대조했다. 기존 공식 엔진 `2d33cc40da36477e`, 256패치, 준비 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`를 재사용했다. 새 엔진 코드 생성은 발생하지 않았다. 검사 전후 기존 패키지와 설치 키트의 실행 파일 세 종 및 package.json 해시가 일치했다. 검사 후 독립 패키지 소스 경로를 원래 판본으로 복원했다.

Windows GNU에서 `cargo check --release --all-targets --offline --locked --jobs 1`은 1분 30초, 종료 0. `cargo test --release --offline --locked --jobs 1 -- --test-threads=1`은 종료 0, 실행 타깃 65개와 결과 요약 75개, 611건 통과, 실패 0, 기본 제외 30건. 두 명령 모두 같은 editor manifest와 `x86_64-pc-windows-gnu` 릴리스 캐시를 사용했다. 기본 제외는 대화형 Win32·사설 데스크톱, 재분석 지점 권한, 별도 PDF 도구·검증 자료 및 합성 자식 프로세스 보조 등에 해당한다. 추가 기능 플래그, 패키징 및 설치는 실행하지 않았다.

검증 로그는 `build/rhwp-wrap/validation-9fc73e84`에 있다. `check.log` SHA-256은 `82e5a6b12131d0f6ef610b9aefd42e540cafa7e74cc60e0cd229eac2bd126b7f`, `test.log`는 `6dd65e7c463490d06ae178fdb54d7ac39ed5525b0de09230fbb518822ab6c05a`다.
