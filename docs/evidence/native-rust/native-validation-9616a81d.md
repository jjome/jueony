# 9616a81d Windows 릴리스 전체 타깃과 기본 스위트

제품 `9616a81d6db9d867d3b1c3e39d112c979d71f449`, 트리 `352b8e0bad8077c541b44f7403de5a58ddeafbd2`, 로컬 ref `codex/jueony-validation-9616a81d`. 독립 소스 변경 경로 195개를 Git 블롭과 대조했다. 35d8c0c0 릴리스의 기존 타깃 캐시 및 공식 엔진 `2d33cc40da36477e` 256패치를 사용했다. 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`이며 새 엔진 코드 생성은 없었다.

- Windows GNU `cargo check --release --all-targets --offline --locked --jobs 1` 종료 0, 57.36초.
- `cargo test --release --offline --locked --jobs 1 -- --test-threads=1` 종료 0, 실행 타깃 67개, 결과 요약 77개, 645건 통과, 실패 0, 기본 제외 30건. 릴리스 컴파일 13분 10초. 기본 제외에는 대화형 Win32·사설 데스크톱, 별도 PDF 도구·자료 및 Windows 권한을 요구하는 시험이 포함된다.
- 가용 물리 메모리는 테스트 빌드 시작 전 6,780,892 KiB, 전용 캐시의 `native_body_page_text_copy` 컴파일 관측 시 6,354,772 KiB였다. 각 링크 직전의 메모리는 별도로 측정하지 않았다.

기존 35d8c0c0 패키지와 키트의 실행 파일 세 종 및 매니페스트 해시는 전후 일치했다. 캐시 소스는 원래 기준으로 복원했다. 새 패키징이나 설치는 수행하지 않았다.

원시 로그는 `build/rhwp-wrap/validation-9616a81d`에 있다. check.log SHA-256 `2aae985618ae0250329f324714243ca5bd1a34cf9e983c2417e87edad96f53c1`, test.log SHA-256 `725a9d0b4c48d3eff8e011aaab66cf9ea5ca640512cf2969a38577dfb0b27f62`.
