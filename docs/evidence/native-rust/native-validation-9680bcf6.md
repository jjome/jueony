# 9680bcf6 Windows 릴리스 전체 타깃과 기본 스위트

제품 `9680bcf6955b762907f22df6515585ff404b41ae`, 트리 `8c8b712b06eb7c1d49c1d7a6a3e75104ea9b2012`, 로컬 ref `codex/jueony-validation-9680bcf6`. 독립 소스 변경 경로 152개를 Git 블롭과 대조했다. 엔진 `2d33cc40da36477e`의 공식 256패치와 f2e8e6d9 빌드에 사용한 캐시를 재사용했다. 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`이다.

- Windows GNU `cargo check --release --all-targets --offline --locked --jobs 1` 종료 0, 1분 56초.
- `cargo test --release --offline --locked --jobs 1 -- --test-threads=1` 종료 0. 실행 타깃 65개, 결과 요약 75개, 630건 통과, 실패 0, 기본 제외 30건. 테스트용 릴리스 컴파일 16분 43초. 기본 제외는 대화형 Win32·사설 데스크톱, 별도 PDF 도구와 자료, 재분석 지점 권한 등을 포함한다.
- 시작 전 가용 메모리 6,088,428 KiB. 약 0.5초 주기의 시스템 전체 링커 관측에서 링크 시작 직전이 관측된 96회 중 최저 1,807,292 KiB였다. 시작 전 검사는 2GiB를 통과했으나 링크마다 2GiB가 유지됐다는 조건은 확인되지 않았다. 테스트는 종료 0이었다.

원시 근거는 `build/rhwp-wrap/validation-9680bcf6`의 `check.log`, `test.log`, `link-memory.log`에 있다. 기존 f2e8e6d9 패키지와 키트의 실행 파일 세 종과 매니페스트 해시는 검사 전후 일치했다. 캐시 소스를 원래 기준으로 복원했다. 새 키트 또는 설치는 실행하지 않았다.
