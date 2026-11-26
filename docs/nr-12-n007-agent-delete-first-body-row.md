# NR-12 N007 반복 제목 표 첫 본문 행 삭제

- 기준 main `350d803459508779e3a56262befba2a41bc1f65b`
- 구현 `9d35c4042d69eae17101ce7feade2c5e82cee87d`
- 메뉴 ID `1823`

현재 한 쪽 문서의 4×2 일반 본문 표에서 반복 제목 직후의 첫 본문 행
한 개를 지운다. 뒤에 본문 행이 남고 삭제할 각 셀이 단일 일반 문단인
경우를 지원한다. 수동 삭제의 행 경계와 모델 보존 검사를 재사용하며
표가 0번 쪽에 남고 전체 쪽 수가 1인지 원자 편집 안에서 확인한다.
삭제될 두 셀 값은 파일명·쪽·행과 함께 로컬 확인창에 표시한다.
모의 전송에는 고정 지시와 슬롯 0 제약만 포함된다. 별도 편집 승인 뒤
선택·리비전·업무·쓰기 가능 여부·원본 신원을 대조한다.

## 실행 결과

- 최종 HWP/HWPX Win32 HWND·WinHTTP localhost 표적은 각 18개 시나리오를
  통과했다. 정상 승인, 전송 거절, 편집 취소, 제목과 뒤쪽 본문 경계,
  슬롯 1·임의 행·값 주입·중복 호출, 셀·탭·업무 변경, 동일 바이트 교체,
  배타 잠금·나중에 읽기 전용으로 바뀐 원본, 보호 셀·잠긴 표, TSF 조합을
  포함한다. TSF 표적은 합성 조합 상태를 사용했다.
- 회귀는 변경·Undo·Redo·복원 상태를 각각 동일 형식으로 저장하고 재열었다.
  4×2에서 3×2로 바뀌며 선택한 행의 두 문자열만 사라졌다. 남은 셀 전체
  텍스트·치수·좌우 위치, 제목 행 위치와 반복 설정·원본 바이트를 확인했다.
- 별도 앱 API 프로브에서 HWP/HWPX의 다쪽과 잘못된 행 경계가 거절됐고,
  정상 사본의 전체 표시 쪽이 저장 전후 일치했다.
- 기존 A037 빈 행 삭제, A035 단순 삽입, N007 수동 삭제·Agent 삽입,
  G098 수직 편집, Win32 메뉴 ID 매핑도 통과했다. 일반 바이너리
  `rustc --emit metadata`와 합성 기능 Windows 테스트 링크는 종료 0이다.

## 재현과 로그

고정 오프라인 256패치 엔진 `2d33cc40da36477e`의 준비 매니페스트 SHA-256은
`f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`이다.
전용 worktree의 `build/rhwp-wrap/a033-cell-bold/n007-delete-build`에
`build.ps1`, `run.ps1`, `metadata.ps1`, `probe.ps1`과 아래 원시 로그가
있다. 캐시를 읽고 현재 wrapper/app 라이브러리와 격리 테스트 바이너리를
순차로 컴파일했다. `run.ps1`은 서로 분리된 TEMP/APPDATA를 사용한다.

```powershell
& $exe native_openai_n007_delete_first_body_row --nocapture --test-threads=1 --include-ignored
& $exe native_openai_n007_first_body_row_menu --nocapture --test-threads=1 --include-ignored
& $exe native_openai_a037 --nocapture --test-threads=1 --include-ignored
& $exe native_openai_a035_simple_row_menu --nocapture --test-threads=1 --include-ignored
& $exe native_n007_repeated_row_menu_uses_current_table_and_preserves_history --nocapture --test-threads=1 --include-ignored
& $exe native_g098_vertical_rows_dispatch_and_round_trip --nocapture --test-threads=1 --include-ignored
& $exe win32_menu_ids_match_only_genuine_menu_commands --nocapture --test-threads=1 --include-ignored
```

중첩·복합 표와 여러 쪽의 편집은 지원 범위 밖이다. 운영 설치 패키지,
실제 OpenAI 호출, 물리 IME와 독립 한글 앱은 실행하지 않았다.

| 산출물 | SHA-256 |
| --- | --- |
| `build.log` | `187f010c4e0b9fabaa44d5a5482d7c5c32bb769e590200bbf72c3e73c445ed4c` |
| `metadata.log` | `7d93099720944db1b78b5782c073f540682ae31ac74e83256a5dca4741b5a39a` |
| `n007-delete-window.exe` | `dbc28ba512dce93cbd826da6e8277579118aa035f42a2408f6179bfc9677018e` |
| `n007-native_g098_vertical_rows_dispatch_and_round_trip.log` | `8f8582ce343c9446dfc16cef579e103d3ff7f09a986fa1778b6676ea333a1ed2` |
| `n007-native_n007_repeated_row_menu_uses_current_table_and_preserves_history.log` | `3cff942875d1543ae9004a1772a6acaa031aab80bb180d427ed22e7a2da66bca` |
| `n007-native_openai_a035_simple_row_menu.log` | `03264c551886dc0626c1b89a8d024048845787d5c472e5d876474dcf7c40d1f0` |
| `n007-native_openai_a037.log` | `3a0ce50c9c10e1e7c729f450f23db750ba9d2920e5e2cba07708e20b21ffe35b` |
| `n007-native_openai_n007_delete_first_body_row.log` | `2528669417523e9009a3737645b57da88d1e01c2f301eb0e8898683623ae0547` |
| `n007-native_openai_n007_first_body_row_menu.log` | `1cd10f7faee24f32899487b3e1cfd926bac228ce53e71d16ab503b46bd07ac28` |
| `n007-win32_menu_ids_match_only_genuine_menu_commands.log` | `2476fad76cdde6deb1836600db827ae980492a3ce4b8a5bc2645f97a36fc32ee` |
| `probe.log` | `112391977526a5c50fe489e30085e790dc9fb81b60a46b5a2b3a1722b04ebf1c` |
