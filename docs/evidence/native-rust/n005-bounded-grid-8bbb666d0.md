# NR-12 N005 HWPX 2×3·3×2·3×3 분할

- 기준 main `8bbb666d00d7a6692f2c0c6bd25a6fcdd895c663`
- 수동 및 래퍼 `7874b8a7860013696a4932cb29f366881690cdae`
- 메뉴 1831 및 승인 경계 `92294e5ca2b4dcbde9ee47d63426e1247db4a61e`

한 쪽 HWPX 단순 본문 표의 직접 비병합 셀 한 곳에서 2×3·3×2·3×3을 기존
수동 행×열 입력에 추가했다. 기존 격자·외곽·이웃·리소스의 원자적 검증과
함께 원래 문단의 렌더 텍스트가 빠짐없이 첫 칸의 세로와 가로 경계 안에
들어오는지 검사한다. 각 축의 단위 나머지는 첫 조각에 남는다.
기존 1×2·2×1·2×2·1×3·3×1 입력도 보존했다.

수동 격리 HWND 검사를 먼저 실행했다. 세 조합 모두 HWPX 재열기에서
Unicode 문단과 글자 굵기·크기, 첫 칸 이외의 빈 값, 모든 조각의 폭·높이,
이웃의 위치·크기, 표 외곽을 확인했다. Undo 한 번으로 네 셀로 돌아갔으며
두 번째 Undo는 아무 편집도 추가하지 않았다.

승인형 메뉴 1831 하나는 새 세 조합의 차원을 로컬에서 입력받는다. 입력 전
셀·원본·탭·업무를 고정하고 입력 후 다시 검사한다. 동형식 사본 사전검증,
고정 지시·슬롯 0, 별도 전송 동의와 편집 승인, 승인 큐를 기존 포트에서
재사용한다. AI 응답은 다른 차원이나 주소를 지정할 수 없다.

최종 실제 HWND·localhost 표적에서 새 세 조합 각각 차원 오류·입력 취소,
전송 및 적용 취소, 슬롯·치수/주소 주입·중복, 승인 전후 셀 변경,
탭·업무·권한·원본·잠금·읽기 전용·합성 TSF를 검사했다. 적용 뒤 새 사본의
같은 형식 저장·재열기, 단일 Undo/Redo, 원본 바이트를 확인했다. HWP·중첩·
다쪽·보호·잠긴 표·zone을 거절했고 3행 조합은 짧은 셀도 거절했다.
최종 Win32 필터 11건, 일반 lib/main 메타데이터 검사 모두 종료 0이다.
1825·1827, A051의 기존 수동과 승인형 메뉴, N003·N008·A048 및 메뉴
ID 매핑을 최종 필터에 포함했다.

## 재현

256패치 준비 엔진 `2d33cc40da36477e` 매니페스트 SHA-256은
`f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`이다.
전용 worktree의 `build/rhwp-wrap/a033-cell-bold/n005-bounded-build`에
`build-manual.ps1`, `relink-test.ps1`, `metadata.ps1`, `run.ps1`과
원시 로그가 있다. 고정 오프라인 캐시를 사용했다. 수동과 최종 시험 링크를
순차로 실행했으며 링크 단계 시작 가용 메모리는 5327020032바이트와
4256768000바이트였다. `run.ps1`은 각 표적에 격리 TEMP/APPDATA를 설정한다.

```powershell
& $manual native_a051_subdivision_menu --nocapture --test-threads=1
& $exe native_openai_n005_bounded_grid_2x3 --nocapture --test-threads=1 --include-ignored
& $exe native_openai_n005_bounded_grid_3x2 --nocapture --test-threads=1 --include-ignored
& $exe native_openai_n005_bounded_grid_3x3 --nocapture --test-threads=1 --include-ignored
```

HWP·복합·여러 쪽·그 밖의 임의 차원은 새 범위 밖이다. 운영 공급자,
설치 패키지, 물리 IME와 독립 한글 앱은 미실행이다.

| 산출물 | SHA-256 |
| --- | --- |
| `build-manual.log` | `ed41f0631f15a6b2b2d8a5b9466042d052effd9175faaaf8a2c8a23856e8507d` |
| `manual-hwnd.log` | `0c6a1073b976a3edf33fc75232fd345ff7129e99a1d8c6b68ca5847616c63862` |
| `metadata.log` | `5aabd5421a410b5335aff08c90202104090641a93c8d5b34688f224073e39e29` |
| `n005-bounded-manual.exe` | `88227133a7501a055102ed497042d7e38b628fb039089998077470a5fe92a305` |
| `n005-bounded-window.exe` | `bada6d673f8fb646bc1f1046f91011b8ce7b2ce29bef333b5604c27ffc2d9f00` |
| `n005-native_a048_menu_confirms_cancels_and_reopens.log` | `307e7633da92a0f028ba4debe74e0585304e620c6523532d0f48dd909746c45d` |
| `n005-native_a051_subdivision_menu.log` | `8aec5b0887522d0b3c9529c6c68a91b62cf7a624979d543fd10044cd6a448534` |
| `n005-native_openai_a048_table_row_split.log` | `5a03d6ae688acd50f5977f96c7ef06b9128aa61c36e159e871a9e37df3974529` |
| `n005-native_openai_a051_subdivision_release_menu.log` | `7a02ecb37ccccc5890ebb4decd8d699b7fbf69bb0709a2a99db28d81088c53c9` |
| `n005-native_openai_n005_bounded_grid_2x3.log` | `ecf591fb22207188570a8fe7820b5b1235c50acbbc269c5b4a4ede1e8c14a745` |
| `n005-native_openai_n005_bounded_grid_3x2.log` | `bef499ec0bae13ea23e593e7f214892447c7c053a7f651aaddf7b7ee2c7c9430` |
| `n005-native_openai_n005_bounded_grid_3x3.log` | `fc8aaab4f9cad929a00d67919a6c8a41b19351d9b6ea4cb00ccbb3980b0d1c73` |
| `n005-native_openai_n005_horizontal_thirds_release_menu.log` | `b1bff42c6170ad0ec925fe0d29eb6a4133d4b014caeb3f9f07c7f4567927a95d` |
| `n005-native_openai_n005_vertical_thirds_release_menu.log` | `876a96eb9f3df6bd4a770ffb5b36e7cbfa36871084c7f92d7a9cb3a5a99d697c` |
| `n005-native_openai_split_primary_release_menu.log` | `6e810216f3992f35de051b20552d26b5b69161d17447c3b2ffe4e56d7c62f8e2` |
| `n005-win32_menu_ids_match_only_genuine_menu_commands.log` | `012eff112df0fb4d2fff442de75cf99c4f455eafc5642fdb1d7c08927d68743b` |
| `relink-test.log` | `358e943ba13c397470a7d889d3426c801919382f18085dacf0a694593eae6bef` |
