# NR-04 G110 Shift+Home/End 본문 줄 선택

현재 구현은 [캐시된 렌더 트리](nr-04-g110-render-tree-line-range.md)를 사용한다. 아래 기록은 이전 구현의 정확도와 처리 시간을 비교하기 위한 측정이다.

기준 `ec7b6c21d7018bb35639a1f7575b0ead8cbfcb81`. Shift+Home/End를 현재 표시 쪽의 일반 가로 본문에 연결했다. 기존 문자 선택 모델에 UTF-8 위치를 넘겨 원래 앵커와 순·역방향을 유지한다. 렌더러 캐럿과 조판 소유를 확인하고, 자동 줄바꿈의 끝은 본문 hit-test까지 같은 바이트를 반환하는 경우에 사용한다. 단일 단, 같은 문단과 표시 쪽을 사용하며 표 셀·그림·사각형·수식·글상자의 현재 선택, 파일 모달, TSF 조합과 그리기 오류에서는 적용하지 않는다. Ctrl+Shift+Home/End 문서 끝점 키는 별도 범위다.

## 재현

검증된 Windows GNU Rust 1.93.1·LLVM-MinGW 및 준비 엔진 `2d33cc40da36477e` 256패치를 사용한다. #16 전달용 `release-b52b40691/receipt.json`을 확인한 뒤 별도 폐기 프로필의 단일 오프라인 링크를 실행한다.

```powershell
cargo test --release --offline --locked -j 1 --config profile.release.opt-level=0 `
    --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu `
    --target-dir build/n010/target --features native-isolated-desktop-tests,model-loopback-tests `
    --bin jueony-editor-native --no-run
```

출력 시험 실행 파일의 `native_g110_shift_line_edges_preserve_body_selection_and_sources --test-threads=1 --nocapture`를 실행한다. HWP/HWPX 합성 두 쪽의 각 본문 줄과 별도 표 셀을 실제 격리 HWND에서 시험한다.

## 실행 결과

#16 패키지 영수증 확인 후 가용 4,240 MiB 상태에서 격리 시험 바이너리를 단일 링크했다. HWP와 HWPX의 각 첫째·둘째 쪽에서 같은 한글·이모지 본문 줄을 로드하고, 실제 HWND 키 메시지로 같은 앵커의 Home 역방향, End 순방향을 번갈아 검사했다. 선택 범위·문단 주소·표시 쪽·문서 리비전이 정확했다. 합성 TSF 조합 중, 파일 모달 플래그, 그리기 실패 상태와 별도 표 셀에서 키를 보내도 선택이나 소유자가 바뀌지 않았다. 단축키 뒤 Undo로 바뀌는 편집이 없고 디스크 원본이 같은 바이트임을 확인했다.

같은 바이너리로 F3 위·아래 시각 줄, Ctrl+Delete 구역 경계, Ctrl+T를 포함한 탭 분리, 메뉴 ID를 확인했다. 오프라인 Rust 표적 총 5건 통과. 선행 Ctrl+Shift+Home/End, 자동 줄바꿈 자체에 대한 새 단축키 HWND 사례, 별도 개체 유형별 HWND 사례, 운영 IME와 정규 설치 검증은 미실행이다.

원본 로그는 작업트리 build/n010에 있다.

| 원본 로그 | SHA-256 |
| --- | --- |
| g110-line-binary.log | 3f2e9e4abfb9c619ace8c152f8da1134385e985d6c794916234d546076adf3fb |
| g110-line-build.log | ed66ef0e6b944910b271f68a19bce2f83a4e7f5d7047fce8db29f9b79d8f680c |
| g110-line-memory.log | 690e2c8430abf3596db18c38016c3813c986b6f660531e555f5fc20885292ca4 |
| g110-line-native_document_tabs_isolate_document_state.log | d72a3dd86ac7fd7fc7666670faa7d72448b7dbbb77687599286b3132054cf45d |
| g110-line-native_f3_and_ctrl_delete_respect_body_section_boundaries.log | 20890cf8552da84c2ded2ab9d948640549f78feb04661dca444c5aaa4829eca7 |
| g110-line-native_f3_up_down_extends_only_proven_body_lines_in_both_formats.log | 43b2bc199b2e38b09a766cde299e545a53c01d952454d771aecbec12ecfba36a |
| g110-line-native_g110_shift_line_edges_preserve_body_selection_and_sources.log | 90ad9a376c8426a7a96f17b8b7b8d18f39bc67c0ae0eacde6e24b825783cd35c |
| g110-line-win32_menu_ids_match_only_genuine_menu_commands.log | 5817de17d3c3a36fa3b4b21ab5497458c93402edaa41a054efb1c9c302566f4e |

최종 격리 시험 실행 파일 SHA-256은 3918c4f775f791c368ed639889d826d1c66eb5c6cef0a40408d1eea27ec01d25 이다.

## 자동 줄바꿈 후속

기준 197236bd967303d554a0459fe628c6303e89b376. 기존 하니스에 한글·이모지 3,200 스칼라를 한 문단에 넣고 뒤에 100개 문단이 붙은 합성 HWP/HWPX를 추가했다. 둘째 표시 줄 양 끝 부근에서 각각 12회 실제 키 메시지를 보낸다. 마우스로 캐럿을 다시 놓는 시간과 페인트는 측정에 포함하지 않으며, 동기 키 디스패치의 중앙값과 최댓값을 마이크로초로 기록한다.

#17 링크 종료 확인 뒤 가용 4,291 MiB에서 단일 링크했다. 첫 실행에서 HWP의 둘째 표시 줄 UTF-8 범위 146..289의 Home 12회는 통과했다. End는 바이트 149에서 289를 선택해야 했으나 바이트 149에 머물고 앵커가 생기지 않았다. 이 실패로 HWPX 자동 줄바꿈과 타이밍 출력까지 진행하지 못했다. 같은 바이너리에서 F3·Ctrl+Delete·Ctrl+T·메뉴 ID 회귀 4건은 별도 통과했다.

후속 코드에서는 종이 우측 여백의 hit-test 대신 마지막 스칼라의 실제 캐럿 위치를 사용한다. 같은 쪽의 아래줄로 내려가며 x 위치가 왼쪽으로 돌아가는 경우에 한해, 현재 줄의 hit-test가 마지막 스칼라 또는 그 직후 바이트를 같은 문단에서 확인하면 줄 끝을 선택한다. 하니스는 양방향의 시간을 각각 출력하도록 수정했다. 지정된 한 번의 링크를 사용했으므로 후속 코드의 새 HWND 실행과 성능 수치는 미검증이다. 기존 단일 줄, 선택 앵커, TSF 및 Ctrl+T 배선은 그대로다.

실패한 실제 실행 로그와 별도 회귀 로그의 SHA-256은 아래와 같다.

| 원본 로그 | SHA-256 |
| --- | --- |
| g110-wrap-binary.log | 5b5530a4f3c0c7a3d1158283851572e2841f261be0532056f253f58f2d2b8580 |
| g110-wrap-build.log | 101c23a0f10a88937e1888a9d77b2044fe10f64dfaea3ca5e06cda0831c4bf56 |
| g110-wrap-memory.log | 2e608c0ff4ece7a2a44adcc048ce602b76304f671a7b279269950ba9475bacaf |
| g110-wrap-native_document_tabs_isolate_document_state.log | 56e7947e2156cea34d0a7a2486cfcb54426d02b7cae15f690575f927f19ea572 |
| g110-wrap-native_f3_and_ctrl_delete_respect_body_section_boundaries.log | 20890cf8552da84c2ded2ab9d948640549f78feb04661dca444c5aaa4829eca7 |
| g110-wrap-native_f3_up_down_extends_only_proven_body_lines_in_both_formats.log | 46226321862e9ae863e57df1a48298c671f166388bd52e5a907ef154894cfb51 |
| g110-wrap-native_g110_shift_line_edges_preserve_body_selection_and_sources.log | 1a676b0dcc122533fb26585f3239b3cdebb268d4e0152c0c0fa753bebafba164 |
| g110-wrap-win32_menu_ids_match_only_genuine_menu_commands.log | 5817de17d3c3a36fa3b4b21ab5497458c93402edaa41a054efb1c9c302566f4e |

## 4f040d4e6 수정본 재검증

제품 소스는 4f040d4e63a41c1ba2f3ef9670d4e8656d446963 그대로였다. 4,249 MiB에서 경쟁 Rust 링크가 없을 때 기존 캐시로 한 번 링크했고, 빌드와 격리 시험은 종료 0이었다. HWP와 HWPX 5쪽 문서 각각에서 첫 쪽 둘째 표시 줄의 UTF-8 범위 146..289를 확인했다. Home과 End를 각 12회 호출해 앵커와 선택 방향, 본문 문단 및 표시 쪽과 리비전이 일치했다. 두 형식의 독립 둘째 쪽과 표 셀, TSF·모달, Undo·원본 바이트 검사도 통과했다. F3 두 표적, Ctrl+T 탭 분리 및 메뉴 ID를 포함한 최종 표적은 5건 통과했다.

| 형식 | Shift+Home 중앙값 / 최댓값 | Shift+End 중앙값 / 최댓값 |
| --- | ---: | ---: |
| HWP | 92.443 / 111.620 ms | 103.711 / 136.144 ms |
| HWPX | 137.660 / 173.713 ms | 144.856 / 163.480 ms |

각 방향은 키 디스패치 12회의 측정값이며 중앙값은 하니스의 정렬된 7번째 표본이다. 이 표는 페인트를 제외한 동기 키 처리의 지연을 보여준다. 반복 캐럿 조회와 전체 디스패치의 비용을 각각 계측하지 않았다. 이 검증 커밋에는 성능 보정이 없다.

End의 정확한 선택 끝점 289는 렌더러가 셋째 표시 줄의 시작 캐럿으로 반환한 첫 바이트다. 편집기 페인트도 같은 active_caret_at 좌표를 사용한다. 선택은 둘째 줄 끝까지 정확하지만 끝점 캐럿은 다음 줄 머리에 표시될 수 있다. 이 좌표 의미는 하니스와 소스 경로를 대조한 결과이며 픽셀 캡처는 하지 않았다.

| 최종 원본 로그 | SHA-256 |
| --- | --- |
| g110-wrap-fix-binary.log | ea9c21dd4e134b805a7e001c93ece599d6fb153d5a6b789f52ba49a4a5a76994 |
| g110-wrap-fix-build.log | 84d0179b6c9070b047756125e489cdc545dfc7dd76d150c2726b44a37f574725 |
| g110-wrap-fix-memory.log | a7a5b0f1339e3bbc4b68a716dd5b88e4277c1295cc7e709202d752dfe80e15ec |
| g110-wrap-fix-native_document_tabs_isolate_document_state.log | 53cac2c592aa951af94eca96fa68debbe3b59e676c95e2ce9ca230c7903d30f5 |
| g110-wrap-fix-native_f3_and_ctrl_delete_respect_body_section_boundaries.log | 6f49538c64bf0854c69ef8feeff266993dc0a66034b8ead10da8f3cd4c5efa44 |
| g110-wrap-fix-native_f3_up_down_extends_only_proven_body_lines_in_both_formats.log | c0be9b0a86c233ac683be8180c5229def434046bcc359ae131e454dcd38d8be4 |
| g110-wrap-fix-native_g110_shift_line_edges_preserve_body_selection_and_sources.log | fc0685e7b7d2ed2fd3dfa0e4035a4967c726c99df77b035991d43be6dc835c17 |
| g110-wrap-fix-win32_menu_ids_match_only_genuine_menu_commands.log | 755c4196a29f4674537435a5f5eebbd4bf535741f07e2a47e783751c4c8faaef |

## 줄 끝 탐색 비용 축소

기준 b3c9768f6c9dedd00e165a8b29077ac1fec9f4a1. 문자마다 캐럿을 조회하던 루프를 UTF-8 스칼라 바이트 배열, 최대 1,024 스칼라의 지수 탐색과 이분 탐색으로 바꿨다. 줄 경계 탐색 자체는 최대 20회 좌표 조회다. 128 KiB 초과 문단, 제어 문자, 조판 순서 또는 본문 hit-test가 일치하지 않는 경계는 선택하지 않는다. End의 다음 줄 캐럿 affinity와 새 표시 쪽으로 넘어가는 경계의 제한은 유지한다. 조판 경계 근처에서 탐색이 지원 쪽 범위를 벗어나면 보수적으로 중단한다.

동일한 5쪽·3,200 스칼라 복합 유니코드 본문에서 키별 12회 동기 디스패치를 측정했다. 가용 4,649 MiB에서 경쟁 Rust 링크 없이 한 번 빌드했다. 두 형식 모두 146..289 바이트, 앵커·표시 쪽·리비전, 모달·TSF, 표 셀 및 원본/Undo 검사를 통과했다. F3·Ctrl+Delete·Ctrl+T·메뉴 ID 포함 표적 5건 통과했다.

| 형식 및 키 | 이전 중앙값 / 최대 | 변경 중앙값 / 최대 |
| --- | ---: | ---: |
| HWP Home | 92.443 / 111.620 ms | 88.307 / 95.377 ms |
| HWP End | 103.711 / 136.144 ms | 83.732 / 87.364 ms |
| HWPX Home | 137.660 / 173.713 ms | 82.357 / 117.190 ms |
| HWPX End | 144.856 / 163.480 ms | 122.079 / 136.441 ms |

누적 키 처리 시간은 줄었지만 82–122 ms 중앙값은 여전히 남는다. 이 수치로 전체 응답성 문제의 해결을 주장하지 않는다. 저장식에서 그린 캐럿 affinity나 전체 조판·TSF·페인트의 분리 비용은 계측하지 않았다. 더 빠른 일반 경로에는 본문 렌더러가 실제 줄의 양 끝 및 소유 주소를 제공하거나 소수 조회로 검증할 수 있는 계약이 필요하다. 현재 병합 결정을 서두르지 않는 경우 안전한 부분 범위는 공용 렌더러 줄 범위가 검증되기 전까지 자동 줄바꿈을 보류하고 확인된 짧은 한 줄 본문에만 제한하는 것이다. 이 후보는 기존 축소 탐색의 자동 줄바꿈 범위를 유지한다.

| 원본 로그 | SHA-256 |
| --- | --- |
| g110-wrap-fast-binary.log | 5893fe1a02f5eff46223bc26d466a745f8bdf11457254bdf15773a5b1426088b |
| g110-wrap-fast-build.log | 56d88e154c8882f8f9bbcb5a3845c0353908f8763a247befb079298faaa3b31e |
| g110-wrap-fast-memory.log | 6df9cec61ae602cfdc20f9e5e87eb639487e88d07ab12ce2e68224e52197ac58 |
| g110-wrap-fast-native_document_tabs_isolate_document_state.log | 0728f95d9dc17c26e6892966643f36ef53e03bf5e8ba1ca41ab4b4381c00de63 |
| g110-wrap-fast-native_f3_and_ctrl_delete_respect_body_section_boundaries.log | fa1bd2a7b5756087046ccca121f23f54a8941de7c2e1f0cfc97ad80fd71d90d0 |
| g110-wrap-fast-native_f3_up_down_extends_only_proven_body_lines_in_both_formats.log | f6a29056792cb64e8fc38fa20d034b7188cfdefe7a0935eb2fcda4b6432c9520 |
| g110-wrap-fast-native_g110_shift_line_edges_preserve_body_selection_and_sources.log | 8ec5ef3592307f45b2cf4603cda355489bd12c55c8a4e449c49c02d8db37f051 |
| g110-wrap-fast-win32_menu_ids_match_only_genuine_menu_commands.log | 755c4196a29f4674537435a5f5eebbd4bf535741f07e2a47e783751c4c8faaef |
