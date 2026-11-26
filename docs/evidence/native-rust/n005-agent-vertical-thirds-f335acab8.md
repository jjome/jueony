# NR-12 N005 HWPX 세로 3등분

- 로컬 기준 main `f335acab80bc02c7c054309257c9b3b5c31f8991`
- 수동 구현 및 시험 `061c0b2300624cfed2930d5656b4f01ee6048c53`
- 1827 승인 구현 및 시험 `118a6ab3259a03e4168cb464e7e12fda5c075daf`

기준의 수동 메뉴와 래퍼는 3×1을 명시적으로 거절했다. 기존 준비 엔진의
격자 분할을 사용해 한 쪽의 단순 HWPX 본문 표에서 비병합 셀 하나의
3×1을 열었다. 원래 한 문단의 표시 문자열과 선행·결과 셀의 세로
범위를 원자 편집 안에서 검사한다. 기존 모델·리소스 비교와 격자·쪽
외곽 검사는 계속 적용한다. 높이의 HWPUNIT 나머지는 첫 칸에 배정한다.

수동 Win32의 3×1을 먼저 실행했다. HWPX 재열기에서 원래 한글/이모지,
글자 굵기·크기, 이웃 셀의 위치·크기, 세 칸의 높이 배분·같은 폭, 표
외곽과 두 빈 칸을 확인했다. Undo 한 번으로 네 셀로 돌아갔고, 두 번째
Undo는 리비전을 바꾸지 않았다.

그 뒤 메뉴 1827을 1825와 같은 전송 동의·고정 슬롯 0·별도 편집 승인·
승인 큐에 연결했다. 같은 형식 사본으로 사전 검증한다. 실제 HWND 및
localhost에서 정상 경로와 중단 조건 16개, 전송 전 비지원 입력 7개를
실행했다. HWP, 중첩, 다쪽, zone, 보호, 표 잠금, 높이가 부족한 셀은
거절됐다. 취소, 임의 좌표·분할 수 및 슬롯 주입, 중복과 승인 후
셀·탭·업무·권한·파일 신원·잠금·읽기 전용·합성 TSF 변경에서 원본
바이트와 편집 상태를 보존했다. 성공 후 HWPX 사본의 저장·재열기,
이웃·서식·높이와 폭, 단일 Undo/Redo를 검사했다.

최종 Win32 필터 8건이 통과했다. 1825, 기존 A051 수동 및 승인형,
N003, N008 및 A048, 메뉴 ID 매핑을 포함한다. 일반 lib/main
`rustc --emit metadata`도 종료 0이다.

## 재현과 원시 로그

공식 준비 엔진 256패치 `2d33cc40da36477e`를 읽었다. 준비 매니페스트
SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`
이다. 전용 worktree의 `build/rhwp-wrap/a033-cell-bold/n005-vertical-build`에
`build-manual.ps1`, `relink-test.ps1`, `metadata.ps1`, `run.ps1`과 로그가 있다.
오프라인 캐시를 사용했으며 수동·최종 링크는 순차 실행했다.
각 링크 단계의 시작 가용 메모리는 3458768896 및 3773657088바이트였다.

```powershell
& $manual native_a051_subdivision_menu --nocapture --test-threads=1
& $exe native_openai_n005_vertical_thirds_release_menu --nocapture --test-threads=1 --include-ignored
& $exe native_openai_n005_horizontal_thirds_release_menu --nocapture --test-threads=1 --include-ignored
```

`run.ps1`이 나머지 회귀 필터와 격리 TEMP/APPDATA를 설정한다.
HWP의 3×1, 임의 N×M 및 복합 분할은 지원 범위 밖이다. 실제 공급자,
설치 패키지, 물리 IME 및 독립 한글 앱은 미실행이다.

| 산출물 | SHA-256 |
| --- | --- |
| `build-manual.log` | `b059fec5083b032bfb1c030bebd12f2f75927b7b485c39b6b1b066bfd07e6d2e` |
| `manual-hwnd.log` | `2ae41ce71ddc181d0edc0d97ab0278be0f8c761accdc3a2652d35bfdb497dd3b` |
| `metadata.log` | `5fa55278ae91b039d805849e572a6c52c2f790345fbfd95a03b270c22a0df7a1` |
| `n005-native_a048_menu_confirms_cancels_and_reopens.log` | `cedea7606102ae37d2f46311e66d52677d9b9dfa8ae6106360624c906efac407` |
| `n005-native_a051_subdivision_menu.log` | `efbedc3f3deeed6352f45cbcc60238014254045987ee04b02ab16a9a5d23cf19` |
| `n005-native_openai_a048_table_row_split.log` | `1a8846b4166b9f7f703abd01131c65a8021ae844078bae4d4a53ccfb8e710e20` |
| `n005-native_openai_a051_subdivision_release_menu.log` | `8ece8396bab59572ca77f242b05a4c0ad10ea2914d8917a3491b9f59d342f25e` |
| `n005-native_openai_n005_horizontal_thirds_release_menu.log` | `e356d0ce359a5019d8657281f8d2ba0c333eea47143152f9f24a142b90105de9` |
| `n005-native_openai_n005_vertical_thirds_release_menu.log` | `0dd3c264bd91e56dfc3b8d7d274e59763536386a819b74f88e13731b12e9edb1` |
| `n005-native_openai_split_primary_release_menu.log` | `88dc24430ca34aa6d9bcba0ba0d2528d5170061fe37c89a3a700d4f981e75c5a` |
| `n005-vertical-manual.exe` | `8aa0c5b466a91645355883febe89032c45999a26d9f002697f0d94e478b391b4` |
| `n005-vertical-window.exe` | `d914a1fa64e6170d28a7b4dbb095c088684109e2868dad29cd4848f2752b9264` |
| `n005-win32_menu_ids_match_only_genuine_menu_commands.log` | `d922b8e39de5204d4200be76084fbc8433013a0000c32564dc46878f85797221` |
| `relink-test.log` | `0091540991844e8ada4d9c3a0dc15f2235a470aa670c67b1031ef9c7d5e788c3` |
