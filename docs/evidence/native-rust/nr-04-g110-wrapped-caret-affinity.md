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
