# NR-09 · 73쪽 휴대용 CLI 읽기 대조

기존 임시 설치의 Windows 휴대용 `jueony-doc.exe`를 사용했다. 키트와 설치본의 매니페스트는 기존 검수 영수증의 SHA-256과 일치했고, 각 설치 CLI의 길이와 SHA-256은 매니페스트 항목과 일치했다.

| 소스 | 매니페스트 SHA-256 | 설치 CLI SHA-256 |
| --- | --- | --- |
| `8ebaa5c5f17833cad27c9fa768597853f6855d37` | `93571143aff8e32b01efd6bfdde2371c717aab72ebb20c40d3e1692363100` | `58df842a519d46323de17c937ec31182f3e20bf89d2b45dd2773d1bb2c009e28` |
| `aa5c7837f99b1be3f1298eca389f98b96fefe455` | `48e46cf1636bc6b38de4867043bcf2187ee62ba08f9a77a4f269270ffbec8cf8` | `67a82ecb8553571f1f02910ff1c1b7ac86631bd68d443d04f307e7d8f8c91797` |

[기존 73쪽 합성 파일](nr-09-ff812573-release-cli-read.md)에서 `jueony-doc.exe inspect <source> 1-73`을 형식별 6쌍, 총 24회 실행했다. 쌍마다 버전 순서를 번갈아 실행했고 HWP와 HWPX의 첫 순서는 서로 반대였다. 24회 모두 종료 코드 0, stderr 0바이트였다. 형식별 12개 stdout은 바이트가 같았다. 매 실행 전후 HWP SHA-256 `b1456ea500e6bfba439f826d952986f7a3359028161b1405fa674f217f960a7a`와 HWPX SHA-256 `8789fc18599ce4c5c12cb51f0a98fdf506e51caab51dc7318f29c2f9daf021cf`가 유지됐다.

| 형식 | 8ebaa5c5 중앙값 (범위), ms | aa5c7837 중앙값 (범위), ms |
| --- | ---: | ---: |
| HWP | 729.88 (699.89–1726.93) | 787.93 (695.97–2082.08) |
| HWPX | 721.32 (676.06–744.37) | 759.75 (703.73–774.21) |

시간은 PowerShell 프로세스 시작과 종료 대기, stdout/stderr 리디렉션을 포함한 벽시계 관측이다. 각 시작에서 Cargo/rustc/ld/lld 0개를 확인했다. 시스템 전체 CPU 사용률 카운터는 이 셸에서 읽을 수 없었다. 이 표본은 통제된 처리량이나 속도 회귀 판정에 사용하지 않았다. GUI와 한글 2024는 시험 범위 밖이다.

원시 경로 `build/nr26/nr09-portable-read-05060a90`. `runs.json` SHA-256 `b71dd3fa76d46a3dea9a7ee6d1e70a9cb19a7d66fa57c6758bdfcbbda3669655`, `binaries.json` SHA-256 `4460e4d07233217833b02e3ad3b8d7d36fb970cb3d050a29ff35bf27373d2f6c`. 실행별 바이트 출력과 오류 파일도 같은 경로에 있다.

작업 저장소의 같은 상대 경로에 원시 파일 50개를 복사하고 지문을 대조했다. `verified-copy.json`에 대조 결과를 기록했다.
