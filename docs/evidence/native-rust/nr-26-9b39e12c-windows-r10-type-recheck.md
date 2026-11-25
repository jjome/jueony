# NR-26 9b39e12c Windows R10 타입 재검증

제품 `9b39e12cd0757b79792386a81821a5bfd398ac70`, 트리 `7faaad163dd1b4d082506aa3d946ec8d0f2d5036`. 분리 Git 아카이브의 커밋 ID와 SHA-256 `3847ad47adf54cb270e7a12c522cb5ed47d686b83e58f07917cb8504aaa87353`를 대조했다. 준비 ID `2d33cc40da36477e`, 패치 256개, 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`를 확인했다. Windows GNU Rust/Cargo 1.93.1과 기존 9a797b58 출력 캐시를 순차 재사용했다.

`cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu`를 고정 스냅샷의 매니페스트에 실행했다.

| 추가 인자 | 결과 | 원시 로그 SHA-256 |
| --- | --- | --- |
| `--all-targets` | 종료 0, 3분 30초, 컴파일러 경고 있음 | 3291e11012f4857aa1c5188247667763c7e0d99531a2414c9f47815b9a10fdcd |
| `--test native_r10_context_boundary` | 종료 0, 1.36초, 미사용 변수 경고 | a6e206d56b6c6641c48a9449f6dc05ce7d63f8efaf878c1ab2a20a358e4a4e20 |

합성 폴더 인용의 초기화가 `WorkspaceCitationOrigin::Folder(folder, relative_path)`를 사용하는 것을 확인했다. a44dbc86의 E0560 두 건은 새 정확 소스에서 재현되지 않았다. 앞선 실패 로그는 SHA-256 `e1ee2642b343a437c2790827318a6e12c6ba1c944647080d1b6d39a7e64d5b1a` 그대로 보존했다. [이전 실패 근거](nr-26-a44dbc86-windows-type-check.md)

R10 실행 회귀는 미실행이다. `build/task17/9b39e12c/run-checkpoint.ps1 -Mode run-r10`은 대형 링크 순번 확보 뒤 동일 소스에서 합성 테스트를 실행하는 명령이다. 정규 설치·실제 외부 연결·운영 계정·한글 2024·물리 장치는 이번 범위에 포함되지 않았다. 제품 소스 및 공용 main은 수정하지 않았다.

원시 로그와 명령·결과 JSON은 `build/task17/9b39e12c/check-4817ed12-1271-4a6b-9213-baaa804f4a2d`와 `check-r10-e705e53b-aa4a-4284-99a3-817e8ccc80eb`에 있다.
