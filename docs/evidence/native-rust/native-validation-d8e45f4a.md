# d8e45f4a Windows A021과 기본 스위트

제품 소스 `d8e45f4ae5690757c0bc5a87b945c596ea61713e`, 트리 `a770ef2a5929590fd6c0ccd5bc3e5c2bfa97993f`. 변경 경로 469개를 Git 블롭과 대조했고 전용 캐시 소스를 실행 후 복원했다. Windows GNU 공식 256패치 엔진 `2d33cc40da36477e`의 준비 매니페스트 지문 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`.

`cargo test --release --bin jueony-editor-native a021_local_story_creation_requires_current_confirmed_review`는 1건 통과, 실패·제외 0, 종료 0, 실행 0.25초였다. 이어 `cargo test --release` 종료 0. Cargo 상위 집계는 70개 타깃과 doc-test에서 680건 통과, 실패 0건, 기본 제외 32건이었다. 하위 프로세스 통과 9건을 포함하는 원시 80행 합계는 689/0/32다. 두 실행에 `--offline --locked --jobs 1` 및 `--test-threads=1`을 사용했다.

정규 설치 바이너리 출처는 기존 06b76286 키트이며 이번에 새 키트를 만들지 않았다. 원시 로그는 `build/rhwp-wrap/validation-d8e45f4a`. `a021.log` SHA-256 `26cbd8184740544bc90bf8a828a07948c2c70f339128ac6e73e936e562ddff6b`, `test.log` `49d68581b3dae62c08620fdfbf76a75deddd2a6d584daebc49e51d476e8ecafc`.
