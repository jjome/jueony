# NR-12 N005 HWPX 한 셀 가로 3등분 승인

- 로컬 기준 main `d09363c9dd8e86b27cfac241ed222452c4b09407`
- 구현 `b63be0f4a4593a549a993490fcec67f6dd0c1ada`
- Win32 메뉴 ID `1825`

기존 수동 1×3 셀 분할의 래퍼, A051의 동형식 사본 비교와 슬롯 0,
별도 편집 모달, 승인 후 큐 적용을 사용한다. 이 진입점은 파일에 연결된
한 쪽 단순 HWPX 본문 표의 직접 비병합 셀 하나를 가로로 나눈다.
새 칸 두 개는 비어 있고 원래 값과 직접 문자 서식은 왼쪽에 남는다.
원래 폭을 HWPUNIT 단위로 셋에 배분하며 나눗셈 나머지는 왼쪽 칸에
더한다. 1825의 탭·업무 스냅샷과 편집 가능 상태는 전송 전, 편집 검토 전,
승인 큐 처리 때 확인한다. 셀, 문서 리비전, 쪽, 형식, 원본 파일 지문과
쓰기 가능 상태도 다시 검증한다. 전송에는 고정 지시와 슬롯 0만 들어간다.

## 실행 결과

- 실제 격리 HWND와 WinHTTP localhost 표적 1건 통과. HWPX 정상
  흐름과 중단 조건 16개, 전송 전 비지원 입력 6개를 확인했다.
  HWP, 중첩, 다쪽, zone, 보호 셀, 잠긴 표를 전송 전에 거절했다.
  정책 거절, 전송·편집 취소, 슬롯 1, 임의 위치·크기, 중복 호출,
  응답 전 셀 변경과 승인 후 셀·탭·업무·업무 보호 변경, 동일 바이트의
  원본 교체, 파일 잠금, 읽기 전용, 합성 TSF 조합을 대조했다.
- 1×3 사본의 같은 형식 재열기에서 세 폭의 정확한 합과 배분, 원래 높이,
  다른 셀 경계와 표 외곽, Unicode 값·글자 굵기·크기, 두 빈 값을 확인했다.
  한 번의 Undo와 Redo 상태도 각각 새 HWPX 사본으로 재열었다.
  입력 바이트와 취소·거절 시 편집 리비전을 확인했다.
- 기존 A051 수동과 승인형 메뉴, N003 병합 주 셀 승인형 분할,
  N008 수동 표 나누기와 A048 표 나누기 승인, Win32 메뉴 ID 매핑을
  실행했다. Win32 필터 총 7건과 일반 lib/main 메타데이터 검사 종료 0.

## 재현

다음 빌드는 지정된 휴대용 릴리스 `release-38f3b91a7/receipt.json`이
생성된 후 시작했다. 해당 파일의 SHA-256은
`9870368daa3ec302b8862006a5e715ec8eacca04b163931aeb127c3f2ebc4848`이다.
256패치 준비 엔진 `2d33cc40da36477e` 매니페스트 SHA-256은
`f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`이다.

전용 worktree의 `build/rhwp-wrap/a033-cell-bold/n005-thirds-build`에서
기존 오프라인 캐시를 사용했다. `build.ps1`은 wrapper, app, 격리 바이너리를
순차 빌드한다. 시험 전용 수정 뒤 `relink-test.ps1`로 같은 제품 RLIB에
링크했다. `metadata.ps1`은 기본 제품 lib/main의 `--emit metadata`를 실행한다.
`run.ps1`은 별개 TEMP/APPDATA와 격리 데스크톱에서 다음 표적을 실행한다.

```powershell
& $exe native_openai_n005_horizontal_thirds_release_menu --nocapture --test-threads=1 --include-ignored
& $exe native_openai_a051_subdivision_release_menu --nocapture --test-threads=1 --include-ignored
& $exe native_a051_subdivision_menu --nocapture --test-threads=1 --include-ignored
& $exe native_openai_split_primary_release_menu --nocapture --test-threads=1 --include-ignored
& $exe native_a048_menu_confirms_cancels_and_reopens --nocapture --test-threads=1 --include-ignored
& $exe native_openai_a048_table_row_split --nocapture --test-threads=1 --include-ignored
& $exe win32_menu_ids_match_only_genuine_menu_commands --nocapture --test-threads=1 --include-ignored
```

HWP의 1×3, 3×1 또는 임의 N×M, 복합·다쪽 분할은 1825 지원 범위 밖이다.
실제 공급자, 설치 패키지, 물리 IME와 독립 한글 앱은 실행하지 않았다.

| 산출물 | SHA-256 |
| --- | --- |
| `metadata.log` | `28f491f47df02f2c6f00c8524913856cc9835165ccb958a2d1661d706be99aa2` |
| `n005-native_a048_menu_confirms_cancels_and_reopens.log` | `2d092a00cf66c3aea4037350b5fd718af6fd3a4fac89c24a31693e2437987b45` |
| `n005-native_a051_subdivision_menu.log` | `8cbf51e4926d7556cb798f99185917d84622c6e152e13f2624f6617d57e49261` |
| `n005-native_openai_a048_table_row_split.log` | `ccfaa2315be3c82109d71d973248d0b66d0f56346020c733de86d98d4307f848` |
| `n005-native_openai_a051_subdivision_release_menu.log` | `2546dfd5c5cc495dcfdc18f087dda1a68ff2d1b0f7ce4b9cd36bb837130b38f2` |
| `n005-native_openai_n005_horizontal_thirds_release_menu.log` | `b8eb1a2120f55776a0dfefa255fb04dadd0816273e3d5e4c4cd8bcaa8a95cc22` |
| `n005-native_openai_split_primary_release_menu.log` | `0cba76f5811f9d93e2b19fb8f7969184a0d4cbfed9b8cad28f723dd861c0c314` |
| `n005-thirds-window.exe` | `4fdb73ba71802f567c117acf1ebcbde4dee073d4b4403956a8e0360b673abc96` |
| `n005-win32_menu_ids_match_only_genuine_menu_commands.log` | `5ca22318d02decb7af36c50d7d9a2f059d5f9e733d36964fafadf1eef4ec8ace` |
| `relink-test.log` | `95c34fcdc5f7a7926765559bc28d2391c8cf4e2e1e8f2b555c8eb10a4da93bac` |
