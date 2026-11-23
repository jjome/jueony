# NR-23 표 셀 문단 치환

N038의 첫 표 명령은 기존 `Jueony::cell_paragraph`와 `Jueony::replace_cell_text`를 사용해 셀 문단 하나의 전체 내용을 바꾼다. 재생은 기록에 저장된 표 위치, 셀 좌표, 표가 놓인 본문 문단과 셀의 변경 전 텍스트를 사용한다. 원래 내용이 다르면 사본의 재생을 중단한다. 장소 식별에는 기록한 좌표와 텍스트가 사용되므로 내용이 동일한 두 표의 의미상 동일성까지 판단하지는 않는다.

## 공용 Window 연결 계약

현재 문서 리비전과 선택한 셀 문단을 `CellParagraphProposal::preview`에 전달한다. 검토 화면은 `review()`가 제공하는 대상과 변경 전후 텍스트를 표시한다. 사용자의 승인 후 `approve()`의 토큰과 현재 리비전을 `DocumentMacro::record_cell_paragraph`에 전달한다. 성공한 리비전으로 문서 표시를 갱신하고 기존 Undo·Redo를 사용한다. 거절된 제안은 폐기한다. 이 분기의 검증은 문서 및 저장소 포트를 사용했다.

## 스키마 호환

기록 저장소는 본문 스키마 1과 구역 스키마 2를 읽는다. 표 셀 명령을 추가하면 해당 업무의 기록 스냅샷을 원자적으로 스키마 3으로 전환한다. 스키마 2에 표 명령이 들어간 파일은 손상으로 처리하여 기존 바이트를 보존한다. 명령이 들어 있는 스냅샷의 최소 버전은 포함된 명령으로 결정한다. 공용 Window 워크플로와는 별도의 저장소 계약이다.

## 재현

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/nr23/target --target x86_64-pc-windows-gnu --lib nr23_
```

`nr23_cell_recording_replays_reviewed_copies_and_preserves_old_schemas`는 HWP와 HWPX에서 다른 편집기 및 적시에 적용하지 않은 승인의 거절, 변경 전 셀 문맥이 다른 재생의 거절, 원본 바이트 보존, 기록 및 사본의 단일 Undo·Redo, 출력 재열기와 이전 기록의 호환성을 검사한다.

Windows GNU 의존성 캐시로 현재 테스트를 빌드했다. `build/rhwp-wrap/nr23/cell-tests.exe nr23_`는 5개 통과했다. `macro_`는 13개 통과했고 Windows junction 권한이 필요한 1개를 건너뛰었다. 로그는 `build/rhwp-wrap/nr23/cell-tests.log`에 있다.
