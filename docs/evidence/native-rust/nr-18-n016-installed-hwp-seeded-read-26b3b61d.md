# N016 설치본의 HWP 합성 보기 레코드 읽기

검수 기준은 `8c69755f3bbed391c9a9346d57628a89806b4303`이다. 공식 설치 키트의 제품 소스는 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, 준비 엔진은 `2d33cc40da36477e`(256패치), 매니페스트 SHA-256은 `4ab8449547ba4aff5aef4a81433f97eecd7e3cf7d393f98bd8057f298f075f00`이다.

설치본 CLI로 합성 HWP를 다시 열어 만든 HWPX 구조에서 열 0의 시작·끝 ID는 10, 열 1은 11이었다. 두 셀의 문자열은 모두 `앞가😀나뒤`였다. 두 실행 모두 같은 HWP 경로·업무·파일 지문을 사용하고 첫 열의 동일한 클라이언트 좌표 (371,136)를 눌렀다. 같은 읽기 전용 HWND 계약에서 ID 10은 UTF-16 선택 [0,3]과 왼쪽 캐럿 X=2로 복원됐다. ID만 11로 바꾼 실행은 기본 위치 [1,1], X=14를 유지했다. 두 새 프로세스는 취소 후 종료 코드 0을 반환했다.

HWP 입력의 전후 SHA-256은 `bd01313bb860edbc02a2184d8967dcc407a19fdb9d03cd6f66ea2602c639dca2`였다. 아래 명령은 폐기용 Known Folder에 읽기 시드만 직접 생성한다. 보기 기록의 제품 게시 경로와 HWPX 재실행은 이번 범위 밖이다.

```powershell
& ./scripts/native-verification/Test-InstalledN016CellField.ps1 -Kit $verifiedKit -ScratchDirectory $newScratch -SeedReadOnly -SeedFormat hwp -Points 371,136,482,136
```

실행 로그는 `build/n016-hwp-seeded-read/run.log`, 구조와 좌표 및 종료 코드 증거는 `build/n016-hwp-seeded-read/run/result.json`에 있다.
