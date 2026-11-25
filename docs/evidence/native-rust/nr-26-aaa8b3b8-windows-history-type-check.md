# NR-26 aaa8b3b8 Windows 통합 타입 검사

제품 `aaa8b3b83ef71fa3350a24ad83ef15a44c3db70e`, 트리 `48180f0ef82cf461dcb5563ecd6032a437648a6b`. 분리 아카이브의 커밋 ID와 SHA-256 `0def1dfd76e5ba460d0797221b1aa862df7b957733c8712a0a415d0b1c8a49b0`를 대조했다. 잠금 파일 SHA-256은 `49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7`이다. 준비 엔진 `2d33cc40da36477e`, 256개 패치 및 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`를 대조했다.

Windows GNU Rust/Cargo 1.93.1로 고정 스냅샷의 매니페스트에서 `cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --all-targets`를 실행했다. 기존 b1a29e31 조합 오프라인 캐시와 작업 17의 Cargo 출력 캐시를 재사용했다. `gix-pack 0.74.2`와 문서 이력 어댑터를 포함해 **종료 코드 0**, 5분 47초였다. 미사용 항목 등의 컴파일 경고는 남았다. 일반 저장 이력·Git 비교·백그라운드 pack·승인 본문 이력·두 문서 검색 통합 경로에서 타입 불일치가 관찰되지 않았다.

이전 b1a29e31 첫 실행은 기본 오프라인 인덱스의 gix 누락으로 종료 101이었다. 이전 실패 로그 지문 `23f9d5dc76820c261919d756121b4df05717cc56643a7556301c80dc25902590`이 유지됐다. 조합 캐시를 쓴 이번 정확한 소스는 첫 검사에서 통과했다. [이전 캐시 대조](nr-26-b1a29e31-windows-gix-type-check.md)

로컬 실행은 `build/task17/aaa8b3b8/run-with-local-cache.ps1 -Mode check`이다. `check-276f6a04-7ba1-49a1-a33a-428ba093b17a`에 명령·결과 JSON과 원시 `output.log`를 보관했다. 원시 로그 SHA-256 `f333810f872a3bf408194d5291f5a32389e2eb6a3214703002222ecc34582979`. HWND 링크, 실행 회귀 및 정규 설치 검수는 미실행이다. 공용 main과 제품 소스를 수정하지 않았다.
