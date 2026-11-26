# NR-04 G110 자동 줄바꿈 끝 캐럿과 같은 줄 되짚기

기준은 910c30491b76e25a7c37bc831024fa833fd55c69이다. 아래 동작은 병합하지 않은 실험의 설계다. 기존 캐시 렌더 트리에서 검증한 동일 본문 줄의 마지막 런 오른쪽과 베이스라인을 사용한다. Shift+End는 기존 반열린 UTF-8 선택의 끝과 앵커를 유지하고, 공유 줄바꿈 바이트에 시각 좌표만 임시로 연결한다. 연속 End는 끝에 머무르고, 이어지는 Shift+Home은 같은 표시 줄의 첫 바이트를 사용한다.

힌트는 문서 버전·쪽·본문 문단·논리 캐럿·앵커와 일치할 때만 읽는다. 페인트의 활성 캐럿에만 연결하며 TSF 조합과 조합 미리보기는 기존 투영을 쓴다. 새 포인터 입력, 입력 상태 초기화, 실제 편집, 탭·쪽 전환과 TSF 조합에서 폐기한다. 표·병합 셀·개체와 검증할 수 없는 클립은 기존 경계를 유지한다. 문서 파일이나 Undo에는 힌트를 넣지 않는다.

## 재현

#16 release-8db0b5893 영수증의 256패치 엔진 2d33cc40da36477e, 기존 Windows GNU Rust 1.93.1·LLVM-MinGW와 폐기 프로필로 실행한다.

```powershell
git apply --check build/n010/g110-affinity-experiment.patch
git apply build/n010/g110-affinity-experiment.patch
. ./build/n010/g110-affinity-env.ps1
cargo test @common --bin jueony-editor-native --no-run
```

격리 시험 실행 파일에 --test-threads=1 --nocapture와 다음 필터를 각각 지정한다.

- native_g110_shift_line_edges_preserve_body_selection_and_sources
- native_f3_up_down_extends_only_proven_body_lines_in_both_formats
- native_f3_and_ctrl_delete_respect_body_section_boundaries
- native_document_tabs_isolate_document_state
- win32_menu_ids_match_only_genuine_menu_commands

## 실제 결과

#16 릴리스 영수증 확인 후 경쟁 Rust 프로세스가 없고 4,667 MiB가 가용할 때 단일 native 링크를 시작했다. 실험 빌드는 성공했다. HWP 첫째·둘째 쪽 및 5쪽 문서의 자동 줄바꿈 143..286 논리 범위는 진행한 단언까지 통과했다. 방향별 12회 동기 중앙값/최대는 Home 0.560/1.037 ms, End 0.753/1.033 ms였다.

실패 지점은 재페인트 직후 Preview의 유효 끝점 힌트 단언이다. 논리 끝점이 맞고 화면을 갱신한 뒤에도 시각적 힌트를 사용할 수 있어야 했으나 결과는 false였다. 해당 실행은 페인트 전의 힌트 생성 여부를 따로 출력하지 않았으므로 렌더러 끝 좌표 검증에서 미생성인지, 페인트/동기화 전후 폐기인지 구별하지 못했다. HWPX, 실제 시각 캐럿 위치, 이어지는 Home, 포인터·탭·편집·TSF 폐기 단언은 첫 실패 뒤 미도달이다. 같은 실험 바이너리에서 F3 두 표적, Ctrl+T 탭 분리 및 메뉴 ID 4건은 별도 실행해 통과했다.

실험 diff를 build/n010/g110-affinity-experiment.patch에 저장하고 제품 소스는 기준으로 복구했다. 패치의 git apply --check는 통과했다. 다음 진단은 End 직후·재페인트 직후의 힌트 존재를 각각 단언하고, 미생성이면 마지막 런의 우측 좌표와 본문 클립을, 폐기면 TSF와 포커스 전환을 분리하는 것이다. 실제 제품 변경은 이 증거 커밋에 없다.

| 실험 원본 | SHA-256 |
| --- | --- |
| g110-affinity-binary.log | 66bf3fef02fdb0ad0cdc253b5b9a09e0353ce1c02921c5582e17ff324cd2b845 |
| g110-affinity-build.log | ab1e05c91d00cfe513d4e6f52b653b9731cbb26046c0f7a703afb4776b1ec9da |
| g110-affinity-memory.log | dc56c077965f40916878a07d7fc349da3b92f6141e1ac20b0edcb268b1e66f3c |
| g110-affinity-native_document_tabs_isolate_document_state.log | f49c313d30639eee87afdef956c1ba0ac7018b1b964690ac219ae27c915786aa |
| g110-affinity-native_f3_and_ctrl_delete_respect_body_section_boundaries.log | b2765d7835f3331983af028ca66ba1a894666adaaaa94561824685d0cbb94e11 |
| g110-affinity-native_f3_up_down_extends_only_proven_body_lines_in_both_formats.log | 9d59d71053c7313ed9aee2ce06aa414a35445d70682b5742f1956ee409e99acd |
| g110-affinity-native_g110_shift_line_edges_preserve_body_selection_and_sources.log | 46247f7712654a46dd6223985a90837b003e272f310e1f8f6b84bfc1f2e5bb6b |
| g110-affinity-win32_menu_ids_match_only_genuine_menu_commands.log | ed3656641b8c8352cd955ca017365e9ced743a5e9cba4a9cd004f3df5534cc1b |
| g110-affinity-experiment.patch | 59b10f29ea178c6302898166b92fab1c450750d45e85a303fb5af802fdb7172e |

## b23dd0589 분리 진단

공용 기준 b23dd058928761190609b9b8f7a863e20d2aff12의 전용 브랜치에서 기존 실험 패치를 재사용했다. 테스트 전용 추적은 End의 래퍼 반환, 입력 직후, 활성 TSF 동기화 직후, 재페인트 전후 힌트와 폐기 호출 위치를 기록한다. 시간 비교 동안 추적은 꺼져 있다.

독립 래퍼의 수정 전 실패에서 HWP 143..286 원문 범위가 정상이고 시각 끝점만 None이었다. 마지막 런 오른쪽은 680.3200000000002 DIP, 본문 클립 오른쪽은 약 680.32 DIP였다. 기존 함수를 좌표에 적용하면서 폭 0.01 DIP를 가정해 클립 허용 오차를 다 소비했고, 소수 반올림으로 오른쪽 비교가 실패했다. 세로 위치와 높이는 클립 안이었다. 글자 런 검증을 유지하고, 캐럿의 가로 점은 경계에 포함하며 세로 높이는 클립 안에 들도록 검증하는 보정을 했다. 동일 렌더러를 쓰며 고정 코어에는 변경이 없다.

수정 래퍼 단위 시험 1건이 두 형식에서 통과했다. #17 종료 후 경쟁 Cargo/Rust 프로세스가 없고 가용 4,702 MiB일 때 native 링크 한 번을 시작했다. HWP/HWPX의 시각 힌트는 End 직후와 TSF 동기화 뒤, 재페인트 뒤 모두 유효했다. 동일 HWND의 양형식에서 143..286 논리 경계와 앵커를 유지했고, End 반복은 끝점에 머물며 이어지는 Home은 같은 줄의 바이트 143을 선택했다. 표시 좌표는 첫 쪽 x=680.32, y=154.2667 DIP로 마지막 글자 쪽이었다. 픽셀 캡처는 하지 않았다.

| 형식 | Home 중앙값 / 최대 | End 중앙값 / 최대 |
| --- | ---: | ---: |
| HWP | 0.589 / 0.812 ms | 0.644 / 0.921 ms |
| HWPX | 0.719 / 0.912 ms | 0.811 / 0.825 ms |

같은 5쪽 시료에서 방향별 12회의 동기 키 처리이며 픽셀 그리기 시간과 추적을 제외했다. HWP에서는 포인터·TSF·탭·편집 후 폐기와 한 번 Undo 및 원본 바이트까지 통과했다. HWPX는 포인터·TSF 폐기와 탭 전환으로 나갈 때 힌트가 지워지는 것까지 확인했다. 그 뒤 전체 시험은 Ctrl+Shift+Tab 한 번에 기존 원본 탭으로 돌아간다고 가정한 하니스 단언에서 실패했다. 테스트만 원래 탭 ID에 도달할 때까지 제한적으로 순환하도록 수정했다. 제품 코드는 두 형식의 End→Home 검증에 사용한 것과 동일하다. 이번 단일 링크 조건에 따라 수정된 하니스와 HWPX의 돌아온 탭·편집 후 검증은 미실행이다. 같은 바이너리에서 F3, Ctrl+Delete, Ctrl+T, 메뉴 ID는 별도로 4건 통과했다.

| 진단 원본 | SHA-256 |
| --- | --- |
| g110-affinity-diag-memory.log | 8b5e6f0b9523bbd33e23ba8131183eb1882355a2b311f447729aee5fd52e5ced |
| g110-affinity-diag-native-binary.log | 3518762cdbac52a8165da2e53ab7c6cdb38d87f86ab321b63452787856888949 |
| g110-affinity-diag-native-build.log | e91acf214d38829ce2c68371da223350283195c8ac81be44deef99abd59cd7b1 |
| g110-affinity-diag-native-memory.log | 6532913a0d050d5423bdf3ca846569ea253a1c6db5f02a0211f8e649c3d37f30 |
| g110-affinity-diag-native-native_document_tabs_isolate_document_state.log | c724ebef64034f7929048b488abe9965b5b4d419480526a589575fc0c87a29b5 |
| g110-affinity-diag-native-native_f3_and_ctrl_delete_respect_body_section_boundaries.log | e9697b352be670b7d256c8da06fa740703da45824bcfddfdd928e622cc823f60 |
| g110-affinity-diag-native-native_f3_up_down_extends_only_proven_body_lines_in_both_formats.log | 37af3479dd5c952b477e2d9ebe0690fae08a48e5cc3e78156152811c65b7a5b0 |
| g110-affinity-diag-native-native_g110_shift_line_edges_preserve_body_selection_and_sources.log | 2349a2ae3ab048a4009f67acd04e33fb974b9226e34fdfd8800835baf753c81c |
| g110-affinity-diag-native-win32_menu_ids_match_only_genuine_menu_commands.log | ba8f62b25255d1a2499d331fb78065469f729c2bd8a7d7f293140f9ef365359f |
| g110-affinity-diag-wrapper-before.log | c03123f298c5271063870b1a07b93062c3d47ad66388f4745a4f5a4a762f2606 |
| g110-affinity-diag-wrapper.log | d1288fb123aff3ec6b7e73a3ffe7f03ee23bf05207e5163cb3bed6eaa050fd5c |

## 4a5fdc8f6 최종 하니스 재검증

제품 및 탭 ID 수정 하니스 커밋 4a5fdc8f630714b4bc8f2c8ae887eded696ab31d를 그대로 실행했다. 3초 간격으로 3.75 GiB 이상과 경쟁 Cargo/Rust 링크 부재를 네 번 연속 확인했다. 마지막 가용 메모리 4,737 MiB에서 오프라인 Windows 앱 시험 실행 파일 하나를 링크했고 전체 표적 5건이 통과했다.

HWP/HWPX 모두 바이트 143..286, 첫 쪽 끝 캐럿 x=680.32, y=154.2667 DIP, 같은 앵커로 반복 End→Home을 확인했다. 모달·그리기 가드, 일반 클릭·탭 복귀·실제 편집·합성 TSF 조합에서 힌트가 폐기됐다. 두 형식에서 원본 바이트와 선택만으로 Undo가 생기지 않음을 확인했고, 실제 편집 Undo 후 본문이 복원됐다. F3·Ctrl+Delete·Ctrl+T·메뉴 ID 회귀 4건도 같은 실행 파일에서 통과했다.

| 형식 | Shift+Home 중앙값 / 최대 | Shift+End 중앙값 / 최대 |
| --- | ---: | ---: |
| HWP | 0.602 / 0.870 ms | 0.555 / 0.741 ms |
| HWPX | 0.552 / 0.891 ms | 0.532 / 0.750 ms |

동일 5쪽, 방향별 12회 실제 키 디스패치의 결과다. 제품 변경 없이 기존 1 ms 내외 범위를 재현했다. 픽셀 캡처·정규 설치·물리 IME는 미실행이다. 최종 시험 실행 파일 SHA-256은 34ff51faf7f13716681094809bb013f701bca75b377560de042a6ee9f997659a다.

| 최종 원본 로그 | SHA-256 |
| --- | --- |
| g110-affinity-final-binary.log | 4171c72541e2d0eea4a1ae72a8b94287668d0c6a883b7044ea411adc782db4ec |
| g110-affinity-final-build.log | 02f1ee3ed8e19bb7f75f35d15243aafd715e0c7f85459e006f277028fc2f1815 |
| g110-affinity-final-memory.log | a1a43023e7b4865a08ff99f1190f5b8be06f404558d516c0c51ed48814847591 |
| g110-affinity-final-native_document_tabs_isolate_document_state.log | 3c1223321238353a5daadd821b972d7255f8ed9ee6ef402c329719f3fb877a4b |
| g110-affinity-final-native_f3_and_ctrl_delete_respect_body_section_boundaries.log | e9697b352be670b7d256c8da06fa740703da45824bcfddfdd928e622cc823f60 |
| g110-affinity-final-native_f3_up_down_extends_only_proven_body_lines_in_both_formats.log | 840d4a15912ad71eb96349564910659b165f9aaf13186635698890b9db53c981 |
| g110-affinity-final-native_g110_shift_line_edges_preserve_body_selection_and_sources.log | af93c7889eaf404d9dfe3935204683b5107d13553204fee01d5518f2b524ac85 |
| g110-affinity-final-win32_menu_ids_match_only_genuine_menu_commands.log | ba8f62b25255d1a2499d331fb78065469f729c2bd8a7d7f293140f9ef365359f |
