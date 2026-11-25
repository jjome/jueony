# NR-12 G098·G123 표 크기 확인 중 원본 변경

기준은 `d7db7582`이다. G098 병합 셀의 행 높이와 G132 중첩 셀 범위는 기존 계약을 유지한다. G123 모달은 탭·편집기·리비전·셀 선택과 파일 경로를 대조하지만, 같은 경로의 바이트가 다른 표로 바뀌어도 기존 검사에서는 대상이 일치할 수 있다. 크기 적용에서만 기존 파일 바인딩 검사를 추가한다. 원본이 바뀌거나 읽을 수 없으면 엔진을 호출하기 전에 기존 오래된 대상 경고를 사용한다. 파일을 연결하지 않은 새 문서의 크기 편집은 기존 포트로 진행한다.

기존 격리 Win32 표적 `native_table_cell_size_modal_guards_target_and_preserves_units_in_both_formats`에 HWP·HWPX 각 원본을 대화상자에서 유효하지만 열 너비가 다른 파일 내용으로 바꾼 뒤 확인하는 사례를 추가했다. 거절 메시지, 열린 문서의 원래 크기와 버전, Undo 없음, 외부에서 바꾼 바이트가 유지되는지 단언한다. 기존 표적의 정상 크기 적용·단일 Undo/Redo·사본 재열기 단언도 유지한다.

성능 측정 종료 후 N016 별칭 보정이 포함된 `3386c04f2b53c4d1d1dd79ece76ebda3b98d58df` 위에서 실행했다. 공식 준비 엔진 `2d33cc40da36477e` 256패치 해시를 대조했다. 기존 Windows GNU 캐시에서 아래 명령에 `-j 1 --config profile.release.opt-level=0`을 추가했다. 첫 실행의 HWP는 통과했고 HWPX는 교체용 문서 생성 시 오래된 fixture 리비전으로 실패했다. 각 형식에서 별도 편집기를 열도록 수정한 뒤, 동일 Win32 표적에서 HWP·HWPX 모두 통과했다. 정상 적용과 원본 교체 거절, Undo/Redo 및 사본 재열기를 실행했다. 로그는 `build/rhwp-wrap/a042-ai/g123-3386c04f-win32.log`이며 첫 실행은 같은 폴더의 `g123-3386c04f-first.log`다.

```powershell
cargo test --release --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- native_table_cell_size_modal_guards_target_and_preserves_units_in_both_formats --include-ignored --test-threads=1 --nocapture
```
