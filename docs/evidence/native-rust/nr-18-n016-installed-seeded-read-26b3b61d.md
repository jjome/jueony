# N016 설치본의 합성 보기 레코드 읽기

검수 브랜치 기준 `53a429c0d2a534de157a3349a24e78bc2c6da0ab`, 실제 설치 키트 소스 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, 매니페스트 `4ab8449547ba4aff5aef4a81433f97eecd7e3cf7d393f98bd8057f298f075f00`이다. 기존 N016 HWPX 시료 SHA-256은 `8730fdf3d1064175ca9f3053933e17df047395f85608ddfa8474008f50703a57`이다.

폐기용 Known Folder에 합성 업무 `1`을 준비했다. `GetFinalPathNameByHandleW`로 얻은 합성 문서와 보기 디렉터리 경로, 문서 SHA-256, 기존 스키마와 필드 범위를 사용해 읽기 검사용 파일을 직접 생성했다. 정규 설치판의 파일 게시 경로는 이 검사의 대상 밖이다.

첫 열 필드 ID `10`에 저장된 UTF-8 방향 범위 `7→0`은 새 편집기 PID `2332`에서 UTF-16 선택 `[0,3]` 및 왼쪽 캐럿 X `2`로 복원됐다. 저장 레코드에서 필드 ID만 이웃 셀의 `11`로 바꾸고 같은 첫 열을 클릭한 새 편집기 PID `20380`에서는 기본 `[1,1]`, 캐럿 X `14`였다. 두 편집기 모두 실제 읽기 전용 창을 취소하고 정상 종료 코드 `0`을 반환했으며 원본 바이트는 유지됐다.

```powershell
& ./scripts/native-verification/Test-InstalledN016CellField.ps1 -Kit $verifiedKit -ScratchDirectory $newScratch -SeedReadOnly -Points 371,136,482,136
```

`build/n016-seeded-read/run/result.json`과 `seed-10.json`, `seed-11.json`이 읽기 대조의 근거다. HWP를 포함한 추가 검사는 실행하지 않았다. 제품·ACL·OS·레지스트리·운영 프로필 변경이나 새 빌드는 수행하지 않았다.
