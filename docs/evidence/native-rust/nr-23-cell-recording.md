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

## 7c1d2ea0 저장된 셀 기록의 Win32 재생

기존 셀 치환 기록은 업무 정의 이름으로 저장했다. 이제 같은 목록의 셀 기록 실행으로 해당 업무 기록을 다시 연다. 직접 편집 가능한 셀 문단에 캐럿을 놓고 기록의 주소·앵커 텍스트·셀 원문·표 기하가 같을 때 검토한다. 승인 후 기존 편집기 식별과 문서 리비전 계약을 사용한다. 새 버튼은 목록 내부 634를 사용한다. 본문 선택 628–629와 빈 표 632–633 및 기존 스키마 1–6 매핑을 유지한다. 기하가 없는 스키마 3 셀 기록은 기존과 같이 재생 전에 다시 기록해야 한다.

```powershell
$out = 'build/rhwp-wrap/nr23-n038'
& "$out/window-tests.exe" native_cell_recording_replays_in_both_formats_and_rejects_complex_cell --include-ignored --test-threads=1
& "$out/window-tests.exe" native_blank_table_recipe_creates_one_undoable_table --include-ignored --test-threads=1
& "$out/window-tests.exe" nr23_win32 --include-ignored --test-threads=1
```

합성 HWP·HWPX 및 격리 업무에서 실제 기록·재생 메뉴와 승인 취소를 실행한다. 복합 대상은 병합 셀 fixture로 검증한다. 동일한 셀 주소의 별도 탭에 승인 토큰을 직접 전달해 거절을 확인한다. 결과의 저장·재열기, 한 번의 Undo, 원본과 기록 보존, 업무 격리를 체크한다. 다른 종류의 복합 표와 설치 패키지는 별도 검증 범위다. 로그는 같은 디렉터리의 build.log와 desktop.log다.
Windows GNU 빌드와 위 Win32 표적 3개가 모두 통과했다.
