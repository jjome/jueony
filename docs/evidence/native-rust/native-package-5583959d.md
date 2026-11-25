# 5583959d Windows 정규 키트와 기본 스위트

제품 `5583959d36f2cd6f9d95b509210d962016ca5e5a`, 트리 `f9ae5f0b1dd99ccd821c8e89d88dc174c31f2e26`, ref `codex/jueony-package-5583959d`. tar SHA-256 `50a2a2fbb5913840d697a317b482a49016668aa76437684225cbd4bbe307fa47`. 변경 경로 330개를 Git 블롭과 대조했다. 공식 엔진 `2d33cc40da36477e`, 256패치, 매니페스트 지문 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`.

Windows GNU에서 `--offline --locked --jobs 1`로 전체 타깃 릴리스 체크(1분 14초), 정규 `--release --lib --bins`(3분 52초), 오프라인 키트 생성, 기본 릴리스 시험을 순차 실행했다. 모두 종료 0. 시작 전 가용 메모리는 정규 빌드 5,854,244 KiB, 시험 빌드 4,086,960 KiB였다.

기본 시험은 `--test-threads=1`로 실행했다. Cargo 상위 결과는 실행 타깃 69개와 빈 doc-test에서 654건 통과, 실패 0건, 기본 제외 30건이다. 하위 프로세스 통과 9건을 포함한 원시 79행 합계는 663/0/30이다. 시험용 컴파일은 12분 08초였다. 설치 실행은 별도이며 214ff8c1 실패 기록은 보존했다. 기존 키트와 입력 지문은 전후 일치했고 캐시 소스는 복원했다.

키트는 `build/rhwp-wrap/package-5583959d/offline-kit`, 원시 로그는 상위 경로에 있다.

```text
8a431355e073372b0667f3fa60d358d5c332cccc45d6fd9114eb928a0b46a858  jueony-editor-native.exe
48b011480670b8567cf878c1275d8d068c9efbb9da59b474e7149114442bf190  jueony-doc.exe
4a41aab709a0a7c8295b5f2b4f043eae744fcdebaf797fa062f038f4fda08547  jueony-workspace.exe
38b082a8753a0631bb33b67429f8d095fd6df46078e65e5ac7163ccfd3838ea2  package.json
```
