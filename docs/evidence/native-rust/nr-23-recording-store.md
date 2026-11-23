# NR-23 기록 저장과 다음 구역 명령 검증

업무별 매크로 저장소에 이름을 지정한 기록을 저장하고 다시 열 수 있다. 기존 치환 정의는 기존 파일에서 읽으며, 기록은 업무 ID에 대응하는 별도 schema 1 스냅샷에 저장한다. 기록에는 명령 순서, 편집 전 본문 범위, 템플릿과 변수 선언을 포함한다. 실행에 입력한 변수 값은 저장하지 않는다.

저장소는 기존 정의와 동일한 잠금, 임시 파일 동기화 및 재검증, 기존 스냅샷 비교, 원자 교체 코드를 사용한다. 같은 이름과 내용으로 저장을 반복할 수 있다. 같은 이름으로 다른 기록을 저장하면 이름 충돌을 반환한다. JSON이 손상되었거나 지원하지 않는 버전이면 읽기와 저장 모두 오류를 반환하고 기존 파일을 보존한다.

## 표적 검사

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/nr23/target --target x86_64-pc-windows-gnu --lib nr23_
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/nr23/target --target x86_64-pc-windows-gnu --lib macro_
```

`nr23_recording_reopen_replays_variable_combinations_and_preserves_invalid_snapshots`는 디스크 재열기, 명령 순서, 한글·이모지·리터럴 자리표식, 정수와 불리언의 조합, 잘못된 타입, 업무별 기록 잠금, Windows 파일 교체 실패와 재시도, 손상 및 미래 버전 파일 보존을 검사한다.

## 첫 구역 명령의 통합 검사 준비

G088의 첫 명령은 기존 `Jueony::set_section_page_setup`을 사용하는 구역 용지 설정으로 지정한다. 명령 포트는 대상 구역과 변경 전후의 용지 설정을 기록하고, 검토에는 두 설정과 대상 구역을 함께 보여 준다. 승인에는 기존 본문 레시피와 같은 편집기 동일성 및 문서 리비전 검사를 적용한다.

- 합성 HWP와 HWPX에서 첫 구역의 여백 하나를 바꾼다. 검토 취소 후 문서와 이력을 비교한다. 승인 후 적용하면 리비전이 한 번만 바뀌고 Undo 한 번으로 원래 설정을, Redo 한 번으로 승인 설정을 확인한다.
- 같은 문서·리비전에서 두 검토를 만든다. 첫 승인 적용 후 둘째 승인을 최신 리비전으로 시도하면 오래된 승인으로 거절한다. 이전 리비전을 직접 전달해도 문서 포트에서 거절하고 첫 결과와 Undo 이력을 보존한다.
- 다른 편집기에서 같은 로컬 버전 번호를 가진 문서를 열고 거절을 확인한다. 양식 사본을 저장하고 다른 편집기로 재열어 용지 설정을 확인한 뒤 원본 SHA-256을 비교한다.

공용 UI의 검토·승인 연결은 01번 통합 단계에서 검증한다.

## 실행 결과

기존 Windows GNU Cargo 캐시를 사용해 rustc 1.93.1로 현재 라이브러리 테스트를 다시 컴파일했다. `build/rhwp-wrap/nr23/recording-tests.exe nr23_`는 2개 통과했다. 같은 실행 파일의 `macro_` 필터는 10개 통과했으며 Windows junction 생성 권한이 필요한 기존 검사 1개는 무시했다. 실행 로그는 `build/rhwp-wrap/nr23/recording-tests.log`에 있다.
