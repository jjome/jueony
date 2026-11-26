# NR-12 N007 반복 제목 뒤 첫 본문 행 삽입

기준은 로컬 main `e37e0088430ebd15e6ef0b15f5ed8084f1db16c1`, 구현은
`bbc0a3272e6b21ec143bb733c243579cd417a931`이다.

AI 메뉴 1821은 한 쪽의 4×2 평면 일반 본문 표에서 반복 제목 바로 다음
행의 현재 셀을 대상으로 한다. 선택한 행 앞에 빈 행 한 개를 추가한다.
래퍼는 수동 반복 제목 경계의 모델 검사와 원자적 행 삽입을 공유한다.
전송 동의 뒤에는 고정 문구와 슬롯 0 스키마를 보내며 원문과 셀 주소는
로컬에서 관리한다. 응답 후 별도 편집 확인이 필요하다. 현재 업무와 정책,
탭, 표시 쪽, 셀, 문서 리비전, 파일 신원과 TSF 조건을 확인한다.

## 검증 결과

- 합성 HWND와 localhost WinHTTP로 HWP/HWPX 각각 14개 시나리오를 실행했다.
  전송 거절, 제목 행과 뒤쪽 본문 행의 거절, 슬롯 1·임의 행 좌표·중복 호출의
  거절, 현재 셀·탭·업무 변경, 배타 파일 잠금, 동일 바이트 파일 교체,
  편집 취소, 정상 승인, 합성 TSF 조합 중 거절을 확인했다. 파일 잠금은
  편집 확인 전에 검출됐다. 실행 중 TSF 상태가 다음 형식의 모달 구동에
  영향을 주는 하니스 문제는 형식별 격리 프로세스로 해결했다.
- 정상 승인에서 리비전 1 증가, 제목 행 두 개와 기존 셀 전체의 문자,
  기존 셀 치수와 좌우 위치, 제목 행의 세로 위치를 확인했다. 같은 형식으로
  저장한 사본을 변경·Undo·Redo·복원 시점마다 재열기했다. 원본 바이트와
  Undo 횟수를 확인했다.
- 같은 앱 라이브러리에 연결한 별도 프로브는 두 형식의 다쪽 문서 및
  잘못된 행 인덱스 거절과 성공 시 재열기 조판 일치를 확인했다.
- A035 일반 승인, N007 수동 반복 제목 메뉴, G098 수직 편집, Win32
  ID 매핑 표적도 모두 통과했다. 기본 기능의 lib/main 메타데이터 검사와
  합성 기능 Win32 테스트 바이너리 링크는 각 종료 코드 0이다.

## 재현

Windows PowerShell에서 이 커밋을 체크아웃한다. 고정 준비 엔진 256패치
`2d33cc40da36477e`의 매니페스트 SHA-256은
`f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`이다.
로컬 오프라인 캐시를 읽고 정확 소스의 래퍼와 앱 라이브러리를 다시 컴파일했다.
빌드와 원시 로그 디렉터리는 `build/rhwp-wrap/a033-cell-bold/n007-build`이다.
기존 캐시를 사용하는 `build.ps1`, `relink-test.ps1`, `metadata.ps1`과
`run.ps1`이 이 디렉터리에 있다. `run.ps1`은 폐기용 TEMP/APPDATA 프로필을
각 표적에 사용한다. 테스트 바이너리에서 아래 필터를 순차 실행한다.

```powershell
& $exe native_openai_n007_first_body_row_menu --nocapture --test-threads=1 --include-ignored
& $exe native_openai_a035_simple_row_menu --nocapture --test-threads=1 --include-ignored
& $exe native_n007_repeated_row_menu_uses_current_table_and_preserves_history --nocapture --test-threads=1 --include-ignored
& $exe native_g098_vertical_rows_dispatch_and_round_trip --nocapture --test-threads=1 --include-ignored
& $exe win32_menu_ids_match_only_genuine_menu_commands --nocapture --test-threads=1 --include-ignored
```

| 산출물 | SHA-256 |
| --- | --- |
| `n007-window.exe` | `50e72ce74fa7b5f481892ce97a4630eb47414097e335dad7a1470a5ec4c2b944` |
| `n007-native_openai_n007_first_body_row_menu.log` | `e35a61e65304dad892cfbc2c21dbfddc70c08ad195ab3e910bc3746cbdd89b35` |
| `n007-native_openai_a035_simple_row_menu.log` | `48eca35d5228a6ce70f6ec4747555f5cf106c6d6b207d2d96463285a63341a71` |
| `n007-native_n007_repeated_row_menu_uses_current_table_and_preserves_history.log` | `8c95bc6b895450e81840e47fee2b4cca9c2be3716bffd02eb6dd9e7a91866c47` |
| `n007-native_g098_vertical_rows_dispatch_and_round_trip.log` | `f215196e3ad5c494ece92b5471855d17536a9b5a4a9ec98836e4e4be83f8e149` |
| `n007-win32_menu_ids_match_only_genuine_menu_commands.log` | `7c85f1af8d28c7036815dd2855e4c7529c8ccdcd08cbe493017084fe19b5a884` |
| `metadata.log` | `abcc1d9a0b2951093ca44cf61720a4ea414130afe53206c7df0709215dad71ff` |
| `probe.log` | `9ab311b562e56b6ad4f3378f82d1ec149894cb02a24e2077a0bfb1a5cb252938` |

시험 범위는 현재 경계에 한정한다. 중첩 표, 여러 쪽의 배치, 다른 삽입
위치는 지원 범위 밖이다. 외부 OpenAI, 운영 설치 패키지, 물리 IME
및 독립 한글 앱은 실행하지 않았다.
