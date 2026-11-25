# NR-18/NR-22 참고 파일 다시 연결

기준 `9b39e12cd0757b79792386a81821a5bfd398ac70`. 기존 참고 파일 모달에서 한 등록을 선택해 새 원본을 고른다. 저장소는 선택 시작 시점의 업무 개정과 등록 ID를 확인하고, 새 파일의 기존 읽기 전용 경로 검증과 Windows 파일 ID를 사용한다. 등록 ID와 표시명을 유지하고 저장 개정을 올려 기존 개정에 묶인 검색과 인용을 만료시킨다. 파일 선택 취소는 저장하지 않는다. 원본 복사·삭제는 이 동작에 포함되지 않는다.

Rust 1.93.1, 기존 Windows GNU 오프라인 캐시 및 작은 하니스를 사용했다. 현재 업무 저장소와 실제 Win32 참고 파일 대화상자를 가져왔으며, OS 파일 선택 결과만 합성으로 제공했다. 하니스는 업무 작업 루트 대화상자 및 무관한 변경 서비스를 제외한다. `build/nr22-relink/harness.exe reference_file_dialog_selects_cancels_checks_replacement_and_detaches --nocapture --test-threads=1` 결과는 1건 성공, 0건 실패, 28건 필터링, 0.22초였다. 취소, 같은 경로 파일 교체 표시, 선택 중 업무 전환·복귀 거절, 새 위치·동일 ID 및 표시명, 해제와 모든 원본 바이트 보존을 확인했다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native reference_file_dialog_selects_cancels_checks_replacement_and_detaches -- --test-threads=1
```

전체 편집기 링크, 설치 UI, 재연결 뒤 기존 서명 인용의 종단 실행은 수행하지 않았다. 로그는 `build/nr22-relink/test.log`다.
