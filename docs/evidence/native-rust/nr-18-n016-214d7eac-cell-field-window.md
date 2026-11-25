# NR-18 N016 루트 표 셀 누름틀 읽기 창

기준 `214d7eac9dc538264a0736d815b08f59ab753091`, 공식 256패치 엔진 `2d33cc40da36477e`. 일반 셀 입력보다 뒤의 읽기 분기에서, 실제 클릭이 검증된 루트 표 셀 누름틀의 조판 구간에 있을 때만 기존 누름틀 명령이 읽기 전용 창을 연다. 일반 셀 캐럿과 셀 블록은 기존 경로를 사용한다.

현재 셀 포커스의 수명에만 주소와 선택을 보관한다. 대화상자를 닫을 때 현재 탭·클릭 소유자·문서 리비전·필드 값이 일치해야 캡처를 수락한다. UTF-16 두 끝점은 방향을 유지한 채 값 내부의 UTF-8 경계로 변환한다. 새 클릭 또는 탭 교체에서 이전 소유자를 폐기한다. 문서 쓰기 및 보기 기록 저장은 연결하지 않았다.

## Windows 격리 검사

Rust 1.93.1 GNU와 로컬 256패치 엔진 캐시로 빌드했다. 최종 링크 진입 직전 물리 메모리는 6,520,786,944바이트였다.

```powershell
$exe = 'build/nr25/n016-214d7eac/window.exe'
& $exe --exact window::window_input_field_test::cell_input_field_test::native_root_cell_input_field_read_dialog_preserves_owner_and_direction --nocapture --test-threads=1
& $exe --exact window::window_input_field_test::cell_input_field_test::native_cell_input_field_boundary_survives_restart --nocapture --test-threads=1
& $exe --exact preview::tests::new_simple_table_activates_a_blank_cell_and_is_undoable --nocapture --test-threads=1
```

세 표적이 통과했다. 합성 HWP와 HWPX에서 각각 실제 편집기 클릭으로 같은 값의 인접 필드 두 개를 열었다. Win32 대화상자의 취소에서 UTF-16 역방향 3→0을 관찰했고, 값 내부 UTF-8 7→0이 캡처됐다. 이웃 필드를 클릭한 뒤 이전 소유자, UTF-8 문자 중간 끝점, 다른 탭과 원래 탭으로 돌아간 뒤의 이전 소유자를 거절했다. Undo가 비어 있는 원본 문서에서 Undo 명령 이후에도 리비전과 파일 바이트가 보존됐다. 별도 일반 셀 표적에서 입력과 기존 Undo도 통과했다.

첫 표적 실행에서는 격리 하니스의 탭 순환 요청이 활성 탭을 바꾸지 않아 탭 복귀 단언이 실패했다. 최종 테스트에서는 기존 테스트 훅으로 실제 탭 활성화·교체 경계를 호출했다. 별도 CLI가 필요한 관리용 병합·단일 셀 표적은 기본 ignore로 실행되지 않았다. 사람의 키 입력이나 모달이 열린 동안 실제 탭 단축키를 입력하는 경로는 검증 범위 밖이다.

로그는 `build/nr25/n016-214d7eac/window-tab-recheck.log`, `block-regression.log`, `plain-cell-regression.log` 및 `memory.log`에 있다.

## 8672b9c8 이식 검증

이식 기준 `8672b9c8a9db2023cb9e4e33040d89f5b13c85dd`, 기존 후보 `9944f6e1b3ebd5113a897dc82ff667574c841e0d`. 충돌한 `story_dialog.rs`에서 기준판의 A002 여러 문단 템플릿, 입력 처리 및 CRLF 정규화를 보존하고, 읽기 전용 선택 템플릿과 변환만 덧붙였다. 일반 셀 입력의 기존 우선순위와 A001/A002의 명령 진입을 기준판과 소스 대조했다. A001/A002와 일반 셀 표적은 이번 이식에서 다시 실행하지 않았다.

256패치 래퍼를 재사용해 최신 앱 라이브러리와 격리 Win32 하니스를 링크했다. 링크 진입 가용 메모리 6,497,325,056바이트. 위 첫 번째 양형식 읽기 창 표적만 실행해 1건 통과, 0건 실패(1.11초)를 확인했다. 실행 파일 SHA-256 `144218a4f171f2ebd3dfec6a0ac85bd7d8cbae6775ed9061374f678c620ce933`. 로그 `build/nr25/n016-8672b9c8/window.log`, 메모리 `build/nr25/n016-8672b9c8/memory.log`.
