# NR-12 N005 HWP 1×2 분할

- 기준 main `d73947d7b7b836031b68c843ca72af76a54f40d1`
- 구현 `bfd4be0830fb2938132e3484586017d991c5ca08`

256패치 공개 엔진 `split_cell_on_grid_native`에 HWP를 직접 열어
단일 표와 두 번째 이웃 표가 있는 경우를 각각 먼저 실행했다. 같은 HWP
내보내기에서 손실 보고 0, CFB 서명 유지, 대상 2×2→2×3, 첫 칸의
`한😀`과 빈 새 칸을 확인했다. 8,501 HWPUNIT 폭은 4,251과 4,250으로
나뉘었다. 대상 외곽 [8787,10203,17001,2564], 이웃 표 외곽
[8787,14650,14000,1282], 본문·셀 글리프 좌표와 저장 캐럿 (0,0,16)은
전후 및 재열기에서 같았다. 본문 raw record는 단일 표 44→48,
이웃 표 포함 62→66이었으며 증분 4건은 대상 내부였다. 대상 HWP
컨트롤 헤더와 나머지 raw record의 내용·순서가 같았다.

초기 래퍼는 HWP를 일괄 거절했다. 포맷 가드를 좁게 푼 뒤 두 차이도
확인했다. HWP 셀의 표준 13바이트 LIST_HEADER 확장은 앞 4바이트에
폭을 캐시한다. 기존 8,501에서 4,251/4,250으로 바뀌는 값을 기대 사본에만
계산해 셀 지문을 검증한다. 확장의 나머지 9바이트는 0이어야 한다.
또한 저장 행 높이 282는 위·아래 여백 141+141과 같았지만 실제 조판
높이는 1,282였다. 행 높이가 그대로인 HWP 1×2에 한해 실제 셀과 글리프
경계가 보존되는지를 확인한다. HWPX의 저장 높이 가드는 유지했다.

래퍼는 한 쪽 한 구역의 비병합 단순 표 한 곳과 선택적으로 이웃 단순 표
한 개를 다룬다. 원자 변경 안에서 전체 조판, 캐럿, 리소스, HWP로 다시 연
섹션 모델과 대상 바깥 raw record를 검사한다. 형식 전환이나 raw 바이트
수정을 수행하지 않는다.

기존 수동 셀 행·열 분할과 승인형 1×2 메뉴 1634의 HWP 경로를 실제
격리 HWND와 localhost에서 확인했다. 전송·편집 취소, 입력 차원 및
모델 차원 주입, 승인 뒤 선택 변경, 읽기 전용, 보호 셀, 병합과 다쪽을
거절했다. 수동 및 승인 성공 결과와 Undo 상태를 HWP 사본으로 저장해
재열었다. 이웃 표, 원래 글자, 단일 단계 Undo와 원본 바이트를 확인했다.
1831의 HWPX 2×3·3×2·3×3, 1825·1827 및 이전 A051·N003·N008·A048
표적, 메뉴 ID 매핑을 포함한 최종 Win32 필터 12건과 기본 lib/main
메타데이터 검사를 실행했다.

## 재현

고정 오프라인 준비 엔진 `2d33cc40da36477e`의 매니페스트 SHA-256은
`f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`이다.
전용 worktree의 `build/rhwp-wrap/a033-cell-bold/n005-hwp-probe`에서
`probe.ps1`은 로컬 캐시로 합성 HWP와 공개 엔진 비교를 실행한다.
`diagnose.ps1` 및 `wrapper-check.ps1`은 모델과 raw record의 차이 및
저장 높이 거절 위치를 조사한다. 진단 래퍼 사본은 무시 경로에 있다.
`build/rhwp-wrap/a033-cell-bold/n005-hwp-1x2-build`의 `build-manual.ps1`은
최종 소스를, `metadata.ps1`은 기본 lib/main을 검사한다.
`run.ps1`은 격리 TEMP/APPDATA에서 모든 HWND 필터를 실행한다.

```powershell
& $exe native_openai_n005_hwp_1x2 --nocapture --test-threads=1 --include-ignored
```

최종 Win32 링크는 시작 가용 메모리 3700207616바이트에서 순차 실행했다.
HWP의 다른 분할 크기, 복합·다쪽, 실제 공급자·설치 패키지·물리 IME 및
독립 한글 앱은 이번 지원 또는 실행 범위 밖이다.

| 산출물 | SHA-256 |
| --- | --- |
| `build.log` | `b3d3d654b281374adf071728b01f4324c89ef24ea90bb114ad7ba1439f6f15e3` |
| `final-metadata.log` | `84f5079190286b4222eda3fa919d87dc2138e4a1f5fd2de25b5ed3d3d1b17948` |
| `hwp-final-window.log` | `3d18362fd248f908cfe76fb1581004e13551a1403cc25500fdb4794214048098` |
| `n005-hwp-1x2-window.exe` | `76235171df51f6e51d36aa49a319da3e35cad85e5743385340bc4cbd44bfa9e1` |
| `n005-native_a048_menu_confirms_cancels_and_reopens.log` | `dab4dcfef38eb3b92f1ee8b8f58cd6f4b2ef8929f15b54d1b27f74929909ce5b` |
| `n005-native_a051_subdivision_menu.log` | `6d397375d4404895c68983f9bd3aa7ba9d26fa609881ed3d7182b8664b7521b4` |
| `n005-native_openai_a048_table_row_split.log` | `f891c1a44cd6648b912dc8ed95ba5fc50d1208ab200a24f5e4a87fcf702e4cb0` |
| `n005-native_openai_a051_subdivision_release_menu.log` | `29467e6c6ec8fd787a9a181e0e0e17f23ed8d5d573be97e79dc0579e37ee8d5f` |
| `n005-native_openai_n005_bounded_grid_2x3.log` | `d420a118af8aff426389781967bb1aca0ae3e53721662b5a3a4e94536c4cd73b` |
| `n005-native_openai_n005_bounded_grid_3x2.log` | `f4d01efdeb4c167271f29591a05d8423d47b95db33576ff109b8f96f75b00908` |
| `n005-native_openai_n005_bounded_grid_3x3.log` | `3e398b6976f5053ff8f4870eb66a665079788968b7cb504498bfe7c1615e8432` |
| `n005-native_openai_n005_horizontal_thirds_release_menu.log` | `247dfb924eb2800302758c2779af60c7c1ee65c984d81554ae2d735b7a24f903` |
| `n005-native_openai_n005_hwp_1x2.log` | `a51a6bb9cf89e2dfb15cabe5c7d1bc1333f996741ca07d4f346a019d09c52ee7` |
| `n005-native_openai_n005_vertical_thirds_release_menu.log` | `8344e7bc8939142a8f2cfa512a8b0a3b0b27a765337406be64e9e13431759cb5` |
| `n005-native_openai_split_primary_release_menu.log` | `3dfcd2b73987c17022999105ad1b217dee38b61eb621a864dea195c1f334e58b` |
| `n005-win32_menu_ids_match_only_genuine_menu_commands.log` | `0bd5942d9fbe0a6d168d5344073e8d1b229d3a59ffdca7ca2d396cd5e3825c50` |
| `probe.log` | `0e3190db02786eb704318f847279ade4a2413b51c45761dcafc2c44990dcce3e` |
| `diagnose-cache.log` | `197ed638dfa0af56b27de884ae1a7c6eb5cd3c9c27e2b9ba0afa1162c42bfc90` |
| `wrapper-check.log` | `da6832d70c2bacd7e1e545efb2bcfa95f30c1f2f5863ce812f38ced2a2c6ffc5` |
