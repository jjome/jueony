# G127 중복 범위 정규 설치 비교

제품 `5583959d36f2cd6f9d95b509210d962016ca5e5a`에 `96d36809`가 포함됨을 확인했다. 기존 폐기 설치본 `build/task17/5583959d/diagnostic/case/Jueony-0.1.0-win-x64`를 사용했다. 공식 키트 매니페스트 SHA-256 `38b082a8753a0631bb33b67429f8d095fd6df46078e65e5ac7163ccfd3838ea2`로 설치 디렉터리 전체를 검증했다. GUI SHA-256은 `8a431355e073372b0667f3fa60d358d5c332cccc45d6fd9114eb928a0b46a858`이다.

기존 합성 `build/task17/27e4b1bc/sparse-five.{hwp,hwpx}`를 사용했다. 네 실행 모두 새 폐기 프로필에서 실제 메뉴 1041과 편집기가 소유한 범위·쪽 순서·인쇄 미리보기 창을 확인했다. 중복 입력 `1,3,1,3-3,5,5`와 중복 없는 `1,3,5`를 넣었다. 두 형식 모두 미리보기의 2쪽 모아보기 첫 장 표식은 ‘문서 1, 3쪽’, 4쪽 모아보기는 ‘문서 1, 3, 5쪽’이었다.

| 출력 | A4 면·슬롯 | 네 출력의 공통 SHA-256 |
| --- | --- | --- |
| 2쪽 모아찍기 | 2면, 이미지 슬롯 `0,1,0` | `0b7a3f072554ffe5d3fc43abe92c8a269b7c9e62768451e6b2111c66060ceaf5` |
| 4쪽 모아찍기 | 1면, 이미지 슬롯 `0,1,2` | `0fb937a7f837f582792993b9a716ddd1f3e81f1b42d59e760fcdf5d154669d32` |

중복 입력과 대조군, HWP와 HWPX의 출력이 모드별로 바이트 단위까지 같았다. 두 지문 모두 이전 페이지 이미지 순서 검수의 정순 기준과도 일치한다. PDF 저장 취소 시 출력이 없었고 원본·작업 사본의 지문이 보존됐다. 네 편집기는 종료 코드 0, 잔여 창 없음이다. [이전 정순 이미지와 시료 지문](nr-25-27e4b1bc-installed-g127-sparse-preview.md)

재현은 기존 `Verify-NativeInstalledPreviews.ps1 -Probe Pdf -SparsePdfFixture <시료> -SparsePdfRange <범위> -SourceRoot <고정 소스> -InstallDirectory <검증 설치> -EditorSha256 <지문> -ScratchDirectory <새 위치>`를 사용한다. HWP에는 `-Hwp`를 추가한다. 로그는 `build/task17/5583959d/` 아래다.

| 로그 | SHA-256 |
| --- | --- |
| `g127-hwp-unique.log` | `7052e30bb80f9785d42f3aad348557a953d8af585b0489ba4ac720fded8e327b` |
| `g127-hwp-overlap.log` | `ab18ee8d6c9d848f9cd5bd033ab1a79a3511ae5017153e4d14700ddbfa97875f` |
| `g127-hwpx-unique.log` | `4511c29ed4d5fc05f2fcfc60fe3471c568215ef1f5a8e7abeea059d12bd15a6a` |
| `g127-hwpx-overlap.log` | `aaf5b4727d2d20d4b29848f206bf6afe729c06944ab66bf1ed3ee09fe96c6058` |

스풀러·실제 프린터, 전역 입력·실사용 프로필, 새 빌드·릴리스 캐시 변경, 공용 main·진행표·원격 변경은 없었다.
