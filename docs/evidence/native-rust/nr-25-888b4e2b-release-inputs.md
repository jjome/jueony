# NR-25 888b4e2b 오프라인 릴리스 준비

고정 소스 888b4e2b20178d80a9b04635527487f28f5a83fc. Cargo.lock SHA-256 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 전용 worktree에 복사한 준비 rhwp 엔진은 2d33cc40da36477e(256패치), 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539다. 기본 로컬 인덱스와 Gitoxide 보조 아카이브를 전용 cargo-home에 복사했다.

기존 Cargo와 rustc가 동시에 실행 중임을 시작 직전 및 재확인에서 관찰했다. 전용 릴리스 실행기는 그 조건에서 빌드 전에 중단했다. 현재 입력에서 Cargo 오프라인 의존 해석과 EXE 세 종의 링크는 아직 확인하지 않았다. 영수증, EXE 해시, 정규 키트 및 포터블 검수 결과는 생성되지 않았다.

~~~powershell
# 고정 checkout 루트에서 다른 릴리스 빌드가 끝난 후 실행
& ./build/nr25/release-888b4e2b/build.ps1
~~~

실행기는 전용 target에서 cargo build --release --locked --offline --jobs 1로 GUI, jueony-doc, jueony-workspace를 빌드하고, 성공한 경우에만 영수증과 키트 및 폐기 경로 설치 검수를 생성한다. 준비 실행기와 중단 로그 build-resume2.log는 build/nr25/release-888b4e2b에 있다.

## 전용 캐시 오프라인 메타데이터

첫 해석은 gix-pack sparse 인덱스 항목이 없어 실패했다(metadata.log). 작업 nr22의 nr22-mixed-888b 캐시에 이미 있는 index와 crate 아카이브를 전용 복사본에 보완했다. 이후 같은 소스의 cargo metadata --offline --locked --format-version 1 --filter-platform x86_64-pc-windows-gnu가 301개 패키지로 성공했다. 이력 어댑터의 해석된 직접 의존에는 gix 0.87.1과 gix-pack 0.74.2가 있다. 결과는 metadata.json, 대기 측정은 wait.log에 기록한다.
