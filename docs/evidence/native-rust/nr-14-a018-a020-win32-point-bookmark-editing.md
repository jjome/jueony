# NR-14 A018–A020 Win32 본문 점 책갈피 편집

기준 `62f0c52af28fbc4e73b4b080a58c8b64e01e0910`. 검증 소스 `53be6854b301b128f47ab6184b6d688c291cc0c4`. 로컬 ref `codex/nr14-a018-a020-62f0c52a`.

기존 A018 추가, A019 이름 변경, A020 삭제 메뉴와 엔진 편집을 사용했다. 서로 다른 탭의 문서 버전 값과 책갈피 주소가 일치할 수 있어 확인을 기다리는 동안 캡처한 Preview 소유자도 비교한다. 같은 탭 안에서는 문서 버전과 현재 본문 캐럿, 편집 대상의 전체 컨트롤 주소를 확인한다.

격리 Win32 검사 6개가 통과했다. HWP·HWPX에서 실제 세 메뉴의 취소·승인, 한 단계 Undo·Redo의 각 상태를 저장하고 독립적으로 다시 열어 본문, 대상과 인접 책갈피의 위치·이름·컨트롤 주소를 비교했다. 기존 G024 검사에서 동명 변경이 거절되며 이동 후 원본과 편집 이력이 보존됨을 확인했다. 동일 주소와 동일 버전을 가진 두 탭 사이에서 이전 탭이 캡처한 세 편집 요청, 같은 탭의 이전 버전 요청, 캐럿 대신 범위가 선택된 경우와 문서 끝 추가를 거절했다. 두 탭 원본 바이트는 보존됐다.

최종 로그는 `build/rhwp-wrap/a018-a020/win32-bookmarks-verified.log`와 `menu-ids.log`다. 초기 경계 검사는 시험 데이터에 이전 문서 버전을 전달해 실패했고, 편집 전 두 형식의 원본을 확보하도록 수정한 뒤 같은 경계를 통과했다. 기존 삭제 검사에서 간헐적으로 데스크톱 정리에 실패했던 공유 방식은 이전부터 설정된 전용 자식 데스크톱 검수 경로로 교체했다.

## Agent 계약

웹 문서 와이어 스키마에 `add_bookmark(target, offset, name)`, `rename_bookmark(name, newName)`, `delete_bookmark(name)`가 선언돼 있고 변경 상세 표시가 연결돼 있다. 이 검수에서 해당 경로를 실행하지 않았다. [웹 와이어 스키마](../../../apps/editor/src/modules/document/public/wire-schema.mjs) · [웹 변경 상세](../../../apps/editor/src/ui/reference-change-details.ts)

네이티브 Agent의 공급자 도구 선언과 응답 디코더는 `replace_body_text`를 처리한다. 승인 경로는 본문 텍스트 범위와 기존 내용을 확인한 뒤 텍스트 일괄 교체를 적용한다. A018–A020은 네이티브 Agent용 등록, 대상 주소와 버전 스키마, 미리보기·사용자 승인·디스패치 연결이 비어 있다. 외부 모델 호출이나 제품 도구 실행 없이 소스로 확인했다. [네이티브 공급자 계약](../../../apps/editor-native/src/model_runtime/mod.rs) · [승인 적용](../../../apps/editor-native/src/agent_review.rs)

## 재현

Windows GNU Rust 1.93.1과 격리 worktree의 준비 엔진 `51a97fdb577378f1`을 사용했다. 엔진 패치는 앞선 G024 기준과 같다.

```powershell
$out = 'build/rhwp-wrap/a018-a020'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'profile/roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'profile/local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$common = '--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target','--features','native-isolated-desktop-tests,model-loopback-tests','--bin','jueony-editor-native'
cargo test @common native_point_bookmark -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/win32-bookmarks-verified.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo test @common win32_menu_ids_match_only_genuine_menu_commands -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/menu-ids.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
```

지원 범위는 현재 본문 점 위치다. 범위 책갈피, 중첩·복합 소유, 독립 한글 앱, 물리 키보드·IME, 네이티브 Agent 실행은 `NOT_RUN`이다.
