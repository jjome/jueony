# N016 설치본의 셀 누름틀 역방향 선택

지정 `package-26b3b61d/offline-kit`을 폐기 경로에 설치했다. 기준은 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, 엔진은 `2d33cc40da36477e` 및 패치 256개다. 소스 아카이브 SHA-256은 `27097b2015e8999a01758f0b603311bb847ae3e25109504e6eedeae1b271aa72`, 키트와 패키지 매니페스트는 `4ab8449547ba4aff5aef4a81433f97eecd7e3cf7d393f98bd8057f298f075f00`이다.

기존 두 형식 시료와 같은 합성 업무 `1`을 폐기용 Known Folder에 준비했다. 파일 경로와 SHA-256을 고정하고 첫 열의 누름틀 ID `10` 위치 `(371,136)`을 클릭했다. 실제 읽기 전용 EDIT의 `가😀나`에서 포인터로 UTF-16 `3→0`을 만들었다. `EM_GETSEL`은 정렬된 `[0,3]`을 반환했고, 실제 캐럿 X `2`는 시작점 X `2`와 일치하며 끝점 X `26`과 달랐다. 두 형식에서 같은 역방향 입력을 확인했다.

취소 후 정규 종료했으나 두 형식 모두 `.cell-input-field.json` 게시가 관찰되지 않았다. 동일 업무에서 동일 경로·지문의 파일을 새 편집기로 열고 동일 셀을 다시 클릭했을 때 선택은 `[1,1]`, 캐럿 X `14`였다. 원본 SHA-256과 프로세스 정상 종료 코드 0은 확인했다. 실제 복원은 실패했고, 파일 게시 또는 보기 바인딩 중 어느 단계가 원인인지는 확정하지 않았다. 재사용 가능한 동일 범위의 검증된 상태 파일이 없어 새 선택 레코드를 만들어 주입하지 않았다.

| 형식 | 최초 PID | 재실행 PID | 원본 SHA-256 |
| --- | --- | --- | --- |
| HWPX | `11676` | `21448` | `8730fdf3d1064175ca9f3053933e17df047395f85608ddfa8474008f50703a57` |
| HWP | `7660` | `20352` | `bd01313bb860edbc02a2184d8967dcc407a19fdb9d03cd6f66ea2602c639dca2` |

```powershell
& ./scripts/native-verification/Test-InstalledN016CellField.ps1 -Kit $verifiedKit -ScratchDirectory $newScratch -RestoreDirection -Points 371,136,482,136
```

로그는 `build/n016-26b3b61d/run.log`, 구조화 결과는 `build/n016-26b3b61d/run/result.json`이다. 제품 코드, ACL과 OS 정책은 변경하지 않았다.
