# NR-26 2e837f77 Windows 이력 통합 타입 검사

제품 `2e837f77618eb56a0d72b6ffedad890265fc0fcd`, 트리 `6b9c51688a65987bb4975de90a1027174c93fac5`. 분리 아카이브 커밋 ID와 SHA-256 `5e4325ad98351f984fe4939cdec8652739d92d9861862bd0f0f13ab89db4a968`을 대조했다. 기존 오프라인 캐시와 준비 엔진 `2d33cc40da36477e`를 재사용했다. 256개 패치, 준비 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`를 대조했다.

Windows GNU Rust/Cargo 1.93.1에서 각 매니페스트를 `cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --all-targets`로 순차 검사했다.

| 매니페스트 및 실행 | 판정 | 로그 SHA-256 |
| --- | --- | --- |
| 앱 `apps/editor-native/Cargo.toml` | 종료 0, 경고 있음 | f38b466b2f9de68a4b7d80c8062b97e53f9b3bb7711c4a56dee4abd8499c69db |
| 별도 `document-history-gix/Cargo.toml`, 첫 실행 | 종료 101, 독립 잠금 파일에 필요한 `bitflags 2.13.2` 아카이브가 기존 캐시에 없었음 | 142621d4c9b8e1d24eda67db46b3d66de22fe841e5b4508aaac8be0928dc6b30 |
| 별도 `document-history-gix/Cargo.toml`, 재실행 | 종료 0 | 254596b847b6c9d6af6a34d877e5a4f9d4785365d7a7f12de5a6172bd9bf3786 |

앱 잠금 파일은 aaa8b3b8과 동일했다. 독립 Gitoxide 잠금 파일 SHA-256은 `83ead5bb0d1bf6da1efa1ec66b5618049bba26127917a3d02dad53aacbecc86d`다. 기존 NR-17 로컬 캐시에서 독립 잠금 파일과 지문이 맞는 14개 아카이브를 전용 캐시에 추가했다. 네트워크를 사용하지 않았다. 추가 목록 로그 SHA-256 `9079a0f9f6cf4d99da66de6573a8dc9ec40618b91a89d6fc39f89e5cc5712dc1`.

좌측 이력, 승인된 AI 구조 편집의 전후 기록, 두 과거 버전 비교, 한글 버전 이름, 굵기 비교 및 저장 재시도 관련 코드의 타입 오류는 관찰되지 않았다. 전체 링크·테스트 실행·정규 설치 및 실환경은 미실행이다. 제품 소스, 공용 main과 진행표는 변경하지 않았다.

`build/task17/2e837f77`의 `run-with-local-cache.ps1 -Mode check`, `run-history-check.ps1 -Mode check-history`로 실행했다. 로그 디렉터리는 각각 `check-6c7ab897-2514-4c77-86b2-738ff95d29c5`, `check-history-2a186f83-2fdf-4fbf-864d-8313a98b81cf`, `check-history-b8fad1dd-bf7c-41c7-ba6b-2b133e8d1124`다.
