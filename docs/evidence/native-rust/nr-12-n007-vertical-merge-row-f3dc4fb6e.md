# NR-12 N007 세로 병합 경계에 빈 행 삽입

기준 `f3dc4fb6e4a771087b384369e2b27688830c842d`, 후보 `refs/heads/codex/n007-vertical-row-f3dc4fb6e`.

[기존 G098 검증](nr-12-g098-exact-vertical-hwp-insert.md)의 HWP·HWPX 수동 삽입 포트를 사용한다. 한 쪽 2×2 일반 본문 표의 왼쪽 열이 두 행에 걸쳐 세로 병합되고 오른쪽 두 셀이 독립인 경우, 오른쪽 둘째 셀을 선택해야 한다. 메뉴 1842의 검토는 왼쪽 병합의 적용 범위와 실제 높이, 추가 행의 높이를 표시한다. 모델에는 앱이 정한 지시와 슬롯 0만 보내며 경계·파일·셀 내용·높이는 로컬에 둔다. 전송 동의와 편집 확인은 별개다.

기존 승인 포트로 편집기·탭·업무·소유 셀·쪽·버전·파일을 대조하고, 조합 중 및 읽기 전용에서는 거절한다. 저장 사본에서 동일한 G098 트랜잭션을 예행하고 다시 열어 렌더된 내용을 비교한다. 행/표 보호, 정확한 높이, 단일 쪽 및 자원 보호는 G098 포트가 다시 검사한다. 1821/1823과 수동 명령은 기존 경로를 사용한다.

## 재현

Windows GNU Rust 1.93.1과 고정 엔진 256패치 `2d33cc40da36477e`의 오프라인 산출물을 재사용한다. `build/rhwp-wrap/a033-cell-bold/n007-vertical-row-f3dc4fb6e`의 `build.ps1`은 가용 3GiB를 확인해 순차 빌드하며 `run.ps1`은 폐기 프로필, 격리 Windows 데스크톱, 합성 localhost 응답으로 다음 필터를 `--nocapture --test-threads=1 --include-ignored`로 실행한다.

- `native_openai_n007_vertical_merge_row`
- `native_openai_n007_first_body_row_menu`, `native_openai_n007_delete_first_body_row`
- `native_openai_a035_simple_row_menu`, `native_openai_a037_empty_row_delete_menu`
- `native_g098_vertical_rows_dispatch_and_round_trip`, `win32_menu_ids_match_only_genuine_menu_commands`

실제 모델·실사용 계정, 복합 병합과 다쪽 표 전반은 범위 밖이다.

## 새 메뉴 양형식 결과

구현 `9731d0098fc21f25d0d95f124a7a399bb4873ea0`. 마지막 단일 링크는 가용 3,640,582,144바이트에서 시작해 종료 0이었다. `relink-final.ps1`과 `run-final.ps1`이 최종 소스의 표적을 실행한다.

HWP와 HWPX 모두 새 행을 적용한 사본에서 독립 행 실제 높이 2,000·2,800·2,800, 왼쪽 병합 높이 7,600 HWPUNIT를 확인했다. 표 원점과 너비, 원래 글자·글꼴·굵기·크기·기울임·밑줄, 삽입 뒤 아래로 이동한 기존 셀, 새 빈 셀, 원본 파일 바이트를 대조했다. Undo 한 번으로 페이지 전체가 복구되고 두 번째 Undo는 무변경이었다. 전송 거절·편집 취소, 다른 실제 경계·탭·업무, 잠긴 파일·같은 바이트 파일 교체·읽기 전용 전환·TSF, 보호 이웃·잠긴 표, 좌표·잘못된 슬롯·값 주입·중복 호출을 각각 거절했다.

첫 통합 검수에서 HWP만 통과하고 바로 이어 실행한 HWPX에 합성 모델 설정이 남지 않아 검수기가 종료 101이었다. 형식별 Win32 테스트를 분리하고 폐기 프로필에서 모두 통과했다. `hwp` 필터는 Rust의 부분 문자열 매칭으로 두 테스트를, `hwpx` 필터는 HWPX를 한 번 더 실행했다.

| 산출물 | SHA-256 |
| --- | --- |
| n007-vertical-row-final.exe | `d991352e0d9b8517f242680b7e8addaea3204124357b4d41a9cb94a822a78dc1` |
| relink-final.log | `e240d2416dedbabb230555afa428db16f422f910bd704f6c50636cfa5be169c5` |
| final-native_openai_n007_vertical_merge_row_hwp.log | `7ab936301946a2046002dcfbc5c194dc46aa2c38ab5957221645f0566b5478e6` |
| final-native_openai_n007_vertical_merge_row_hwpx.log | `f7a59deccce63d9ad944c1fad91bdcd4aa81d06960fdc9b93f09e1d42e89574e` |
| initial-combined.log | `d4e128affef6495a64c4538bf74c948f9e17b34267317f4ae5889bcc6e4770fb` |

최종 run-final.ps1 종료 0. 여덟 필터에서 기존 반복 제목 삽입 1821·삭제 1823, 비병합 A035/A037, 수동 G098 및 메뉴 ID 매핑도 통과했다. final-run.log SHA-256 bc7784aee49c46df5b9846bc69bfcd34e6db5ad5eff01774bc544848212a1051.

## 1842 확인창 높이 보완

기준 `7422e130d4f6614a9894dca7df6c982d5b7d046e`. 확인창의 기존 병합 높이는 원본 렌더에서, 새 병합 높이와 추가 행 높이는 G098 편집을 적용한 예행 사본의 3×2 실제 렌더에서 읽는다. 동일 표의 왼쪽 병합 한 곳과 오른쪽 0–2행의 독립 셀 세 곳을 확인한다. 예행 사본 저장 후 기존 전체 페이지 대조가 같은 형식 재열기의 렌더를 확인하며, 일치하지 않으면 승인 준비를 중단한다.

테스트는 실제 HWND 확인창에서 읽은 세 높이와 원본/저장된 HWP·HWPX 사본을 각각 렌더해 얻은 값을 직접 대조한다. 기존 양형식 보호·취소·Undo 및 행/메뉴 회귀와 함께 실행한다. 같은 오프라인 준비 엔진과 앱 RLIB를 재사용하며 `relink-measured.ps1`, `run-measured.ps1`을 실행한다.

구현 `134aa17add6e9554b505290974c4c8ece4ae2f79`. 마지막 링크는 가용 3,531,456,512바이트에서 한 잡으로 시작해 종료 0이었다. HWP·HWPX 확인창의 기존 병합 4,800, 새 병합 7,600, 추가 행 2,800 HWPUNIT가 원본·저장 사본 실측과 각각 일치했다.

최종 run-measured.ps1 종료 0. 이전 여덟 Win32 필터, 1821·1823과 비병합 행 편집, G098 수동, 메뉴 ID가 모두 통과했다.
- n007-vertical-row-measured.exe SHA-256 f57cd5b02ef0b81f7691ad7703b2ab545baf9c0fd54194c66d2c6305c4106bd9
- relink-measured.log SHA-256 f6717aefa19159fcf84c62b583e5c5ace0557d5cea2fe16ed852d1bce1e73258
- measured-run.log SHA-256 bc7784aee49c46df5b9846bc69bfcd34e6db5ad5eff01774bc544848212a1051
- measured-native_openai_n007_vertical_merge_row_hwp.log SHA-256 705f637caa7e39b54a719707edd584dbac08a13cbefe0f6732eed6aaa9551d08
- measured-native_openai_n007_vertical_merge_row_hwpx.log SHA-256 fb339827dc87aefb66971c1dddd965c5383a8e68ea03e2df3f858511dd7f3956
