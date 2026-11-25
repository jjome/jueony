# NR-22 N033 설치본 판본과 근거 없음

제품 `a3b1c564223b8fbabe86bf54347937bd2af6b811`, 키트 매니페스트 SHA-256 `f8b454546adcd00256e515e16365ae8889c3521b2c8b088e4c828f9041a26218`, GUI SHA-256 `a4172e021d7384b12d2402d1e04b8e4d084cb0eced815a567a66c1abcf464b1e`. 공식 설치기로 독립 설치하고 이 검수에만 쓰는 폐기 Known Folder와 연결 사본을 사용했다. [구본 제외 계약](nr-22-n033-retired-evidence.md) · [기존 판본·날짜 시험](nr-22-n033-linked-edition-generation.md)

기존 합성 시험의 문서 메타데이터와 본문을 HWPX 시료에 넣었다. 파일명 `archive.hwpx`의 실제 판본은 버전 3이고 완료 예정일은 2026-10-24다. `retired.hwp`는 설치 CLI로 변환한 버전 2이며 `상태: superseded`, 완료 예정일 2026-10-17이다. `draft.hwpx`는 발행일만 표시하고 완료 예정일은 추후 공지한다고 적었다.

실제 **참고 자료와 AI 요청 → 연결된 참고 문서 선택 → 참고 자료 인용문 선택 → 질문 검색**에서 한 번에 한 문서를 선택했다. 모든 질문은 `전시관 환기 공사 … 완료 예정일` 형태다.

| 선택 자료 | 질문의 판본 지정 | 결과 |
| --- | --- | --- |
| `archive.hwpx` | 최신 | 인용 1건, 읽기 전용 원문 2026-10-24 |
| `retired.hwp` | 최신 | 자료 부족, 인용 선택·원본 확인 비활성 |
| `retired.hwp` | 미지정 | 자료 부족, 인용 선택·원본 확인 비활성 |
| `retired.hwp` | 이전 | 인용 1건, 읽기 전용 원문 2026-10-17 |
| `draft.hwpx` | 최신 | 자료 부족, 인용 선택·원본 확인 비활성 |

승인 전에 각 대화상자를 닫았고 편집기는 종료 코드 0이었다. 시료·편집기 사본·연결 사본 및 폐기 업무 파일의 전후 SHA-256이 일치했다. 공급자·응답·키 창은 관찰되지 않았다. 날짜가 다른 표 행, 구·신본 동시 선택 순위 및 네트워크 패킷은 이번 설치 검수에서 계측하지 않았다. 새 빌드와 모델 요청은 수행하지 않았다.

`build/n033-installed-a3b1`에 세 합성 입력, 설치 영수증, 고정 제품 helper, 기존 설치 하니스에서 질문 버튼 115와 자료 부족 상태 확인을 연결한 `probe.ps1`을 보존했다. 초기 실행에서 같은 확장자의 두 시료가 작업 폴더명을 공유해 중단됐고, 입력 파일명별 폴더를 사용한 최종 실행에서 5건이 모두 통과했다.

```powershell
& "$out/probe.ps1" -PortableTestHelper "$out/helper.ps1" -InstalledEditor $editor -EditorSha256 a4172e021d7384b12d2402d1e04b8e4d084cb0eced815a567a66c1abcf464b1e -Documents @("$out/archive.hwpx","$out/retired.hwp","$out/draft.hwpx") -ScratchDirectory $newScratch -SearchText '완료 예정일' -SkipSelectionRead
```

`installed-final.log` SHA-256 `e612fb645a6123b15d29a7055177ad54f29dbab467b2493aa3439202de5cb9fe`. `probe.ps1` SHA-256 `d05a51fca46c60915bc0da78fcd86aa9344bbd97e0cf37bdd70d5e4cf13a3ed4`.
