# NR-22 N033 설치본 세 자료 동시 선택의 첫 인용

제품 `a3b1c564223b8fbabe86bf54347937bd2af6b811`, 키트 매니페스트 SHA-256 `f8b454546adcd00256e515e16365ae8889c3521b2c8b088e4c828f9041a26218`, GUI SHA-256 `a4172e021d7384b12d2402d1e04b8e4d084cb0eced815a567a66c1abcf464b1e`. 검증된 설치 실행 파일을 재사용하고 새 폐기 Known Folder와 작업 폴더를 썼다. [단일 자료 검수와 설치 지문](nr-22-n033-a3b1c564-installed-editions.md)

같은 업무의 연결 폴더 하나에서 최신 `archive.hwpx`, 구본 `retired.hwp`, 관련 문구를 가진 `draft.hwpx`를 동시에 선택했다. 앞의 두 파일은 단일 검수 시료의 복사본이다. 초안에는 환기 공사 날짜가 없고 별도 문단의 조명 공사에만 같은 날짜 양식의 2026-10-25를 넣었다. 실제 인용 창에서 질문별로 **질문 검색**을 한 번 눌렀다. 행 개수와 첫 행의 읽기 전용 원문을 별도로 확인했다.

| 질문 | 결과 수 | 첫 인용 |
| --- | ---: | --- |
| 전시관 환기 공사 최신 완료 예정일 | 3 | 환기 공사 2026-10-24 · 본문 2번째 문단 |
| 전시관 환기 공사 이전 완료 예정일 | 4 | 환기 공사 2026-10-17 · 본문 2번째 문단 |
| 수장고 소방 공사 최신 완료 예정일 | 0 | 자료 부족 · 인용 선택 및 원본 확인 비활성 |

첫 인용의 순위와 결과 건수만 기록했으며 하위 행의 정확도는 평가하지 않았다. 조명 날짜는 별도 본문 문단에 두었고 표 행은 검수하지 않았다. 승인 전에 취소했고 편집기는 정상 종료했다. 세 입력과 세 연결 사본, 편집기 사본 및 폐기 업무 파일의 전후 SHA-256이 일치했다. 새 빌드나 외부 공급자 요청 없이 실행했다.

`build/n033-top1-a3b1`의 `probe.ps1`은 이전 설치 하니스의 소유자 확인과 폐기 프로필 검사를 유지하고, 3행 선택 상태·인용 행 수·첫 행 원문 검사를 추가했다. 검증된 설치 GUI, 제품 helper 및 새 작업 폴더를 지정해 재현한다.

```powershell
& "$out/probe.ps1" -PortableTestHelper "$out/helper.ps1" -InstalledEditor $editor -EditorSha256 a4172e021d7384b12d2402d1e04b8e4d084cb0eced815a567a66c1abcf464b1e -Documents @("$out/archive.hwpx","$out/retired.hwp","$out/draft.hwpx") -ScratchDirectory $newScratch -SearchText '완료 예정일' -SkipSelectionRead
```

`test.log` SHA-256 `aaf963b2ba5abab47ae550be7765a5265db127aecd4cc47153b70d55f5ad2ece`, `probe.ps1` SHA-256 `e6a3bfd1626a23e04c2ec6b408b202cbf3d7bd5d26bc247f44ac6accf461f695`, 변형 `draft.hwpx` SHA-256 `a7ddb5ab35247f5c373db2c9aeefdaa124e8bf06b4835cb7841564869715baa2`.
