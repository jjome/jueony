# NR-22 업무 관리의 연결 참고 파일

기준 `d1f1b6a9`. 업무 관리의 **참고 파일** 버튼은 현재 업무의 소유 모달을 연다. 표시명을 입력하거나 파일명을 기본값으로 사용해 Windows 파일 선택기에서 파일 하나를 고른다. 목록에는 표시명이 나오며, 파일을 선택하면 원본 위치와 읽기 전용 연결 상태를 확인한다. 읽을 수 없거나 파일 ID가 달라지면 이동·교체·읽기 실패 가능성을 표시한다. 연결 해제는 기존 업무 메타데이터만 변경한다.

Windows GNU 전체 편집기 테스트 크레이트를 메타데이터로 타입 검사했다. 별도 하니스는 실제 업무 저장 모듈과 Win32 대화상자를 사용하고, 파일 선택 응답만 합성으로 주입했다. 표시명 연결, 취소, 동일 바이트 교체 표시, 연결 해제 및 원본 바이트 보존을 확인했다. 최초 하니스는 원본과 스냅샷 저장 폴더를 같은 폴더로 구성해 저장 단계에서 실패했다. 외부 원본 폴더와 폐기 프로필을 분리한 실행은 1건 통과, 0건 실패, 0.08초였다. 로그는 `build/nr22-single-dialog/run.log`다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native reference_file_dialog_selects_cancels_checks_replacement_and_detaches -- --test-threads=1
```

설치본 메뉴 조작 및 실제 Windows 파일 선택기는 미실행이다. 상태 확인은 기존 읽기 API를 호출하므로 최대 32 MiB 읽기의 응답 시간은 별도 계측이 필요하다.
