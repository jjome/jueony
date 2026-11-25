# N040 26b3b61d 정규 설치 양식 사본

로컬 main 점검 기준 `dfbecfe1a4c063eac05ea0aae61761526ffd14de`, 정규 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, 엔진 `2d33cc40da36477e` 256패치. 공식 키트와 게시본에서 패키지 매니페스트, 엔진 출처와 세 실행 파일의 SHA-256을 기존 영수증과 대조했다. [전체 지문](nr-25-26b3b61d-installed-section-consent.md)

main 고정본의 기존 `nr-23-n040-installed-form-copy.ps1`을 폐기 스크래치에 복사하고 이전 매니페스트 상수만 정확한 `4ab8449547ba4aff5aef4a81433f97eecd7e3cf7d393f98bd8057f298f075f00`으로 교체했다. 제품 고정 소스를 `-SourceRoot`로 지정하고 빈 폐기 Known Folder 가드를 유지했다. 적응본의 SHA-256은 `255a4374a4741caa6422224f22735755247e130c693448007a5058c5825d2687`이다.

한 번의 하니스 실행에서 HWP·HWPX 모두 실제 합성 양식 선택·입력, 검토 취소, 승인 뒤 저장 경로 취소, 기존 대상 거절을 확인했다. 새 경로에서는 같은 형식의 사본과 새 탭이 열렸다. 설치 CLI와 별도 GUI 프로세스로 재열었고, ‘검토 완료’가 저장됐으며 `PLACEHOLDER`가 제거됐다. 하니스는 원본·기존 대상과 재열기 전후의 사본 지문을 확인했다. 종료 코드 0.

| 형식 | 원본·기존 대상 SHA-256 | 승인·재열기 사본 SHA-256 |
| --- | --- | --- |
| HWP | `d0cf25737c7763d384a06bf96b2100b0eefe79af8ebf6141fae26076e36d5555` | `aa14b1005b29effae51fb0a56d424f9c77dd29bdbf98ba8de2aa9dbaefbe4200` |
| HWPX | `8a1fb5d5d2af82a70fdbaddaf9c58eccb1cade8729559e20169d1fdd26d8175f` | `26f4a97e8c20eef0817abe51fad37a1545c72bb1b9d14be376cfd3e930cc8c1b` |

로그 `build/task17/26b3b61d/n040-installed/run.log` SHA-256은 `afbbcb4a28e7ee36bc3bfa6706b4e9f202b4dfd8f19a7c0dae5d0088b275ffe0`이다. 재현은 적응본에 `-SourceRoot <제품 고정 소스> -InstallDirectory <기존 게시 위치> -ScratchDirectory <새 폐기 경로>`를 지정한다. 기관 실자료·사용자 설정·네트워크·새 빌드·제품 코드·공용 main·진행 문서·원격 변경은 없었다.
