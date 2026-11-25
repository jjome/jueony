# 1838b81b Windows 정규 키트와 기본 스위트

제품 `1838b81be81d7c408a754f0ad8958b7fc6fc6cb6`, 트리 `bda53457859cc75f8c76e21beff087262c7095cd`, ref `codex/jueony-package-1838b81b`. tar SHA-256 `a6758ae744efa8eb7f15a2e869685066859f1df91e7150daf2438dba549fb629`. 독립 소스 변경 경로 361개를 Git 블롭과 대조했다. 기존 256패치 엔진 `2d33cc40da36477e` 준비 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`.

Windows GNU `--offline --locked --jobs 1` 전체 타깃 릴리스 체크는 1분 15초, 설치 전 정규 `--release --lib --bins`는 3분 43초, 패키지와 오프라인 키트 생성은 종료 0이었다. 작업 15의 링크 종료 확인 후 정규 빌드를 시작했다. 시작 전 가용 물리 메모리는 체크 5,924,664 KiB, 정규 빌드 5,609,568 KiB, 기본 시험 빌드 5,763,304 KiB였다.

기본 릴리스 스위트 `--test-threads=1` 종료 0. Cargo 상위 집계는 69개 실행 타깃과 빈 doc-test에서 658건 통과, 실패 0건, 기본 제외 30건이었다. 하위 프로세스 통과 9건을 합친 원시 결과 79행은 667/0/30이다. 시험 컴파일은 11분 54초였다. 기존과 새 키트 및 입력 지문을 재대조했고 캐시 소스를 복원했다.

작업 17·15의 설치 입력은 `build/rhwp-wrap/package-1838b81b/offline-kit`이다. 설치 실행은 이 검증에 포함하지 않았다. 원시 로그는 상위 디렉터리에 있다.

```text
fea2b585be1ed66c77c8b7ac6984ccb08861a6ef749479e1e72a98dac8e68680  jueony-editor-native.exe
8ac44ef595f3822f67acf209693fe1ea7708eba747721736051a997f98b1012d  jueony-doc.exe
63a12fc15b1911844cda5f9aecf87ac0ba4a369eefc111b7587595f8ae99e092  jueony-workspace.exe
df138f33e19f255c1506088695e27f2fff2653a5309cb02e2841419a7b949260  package.json
```
