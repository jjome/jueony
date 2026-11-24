# G091 자동 복구 동반 발행

기준 `e4e3ac177419ae5a56ce5f5838c06c5594c89204`, 엔진 `14adbbf83c779371`의 255개 패치. 미저장 활성 리비전에서 현재 쪽의 정확한 Rectangle 선택을 확인한다. 같은 스냅샷을 다시 열어 지정 쪽 하나, 유일한 직접 글상자, 소유·텍스트·범위와 본문 캐럿을 확인한 경우에만 동반 발행 후보를 보관한다.

자동 복구 작업은 기존 v3를 먼저 발행한다. 동반 발행을 시도하면 저장소 쓰기 잠금 아래 v3 헤드를 다시 확인하고, 업무 잠금 아래 자동 복구 시작 시 고정한 업무 ID와 업무 저장소 리비전을 대조한다. 업무 저장소 리비전은 활성화 변경보다 넓은 보수적 세대로 사용한다. 채팅이나 설정 저장으로 리비전이 바뀌어도 현재 자동 복구 세션은 이후 동반 발행을 생략할 수 있다. v3 본문은 기존 경로로 계속 저장한다. 동반 파일의 실패는 성공한 v3를 롤백하지 않는다.

```powershell
& $storeTests --exact recovery_store::tests::companion_candidate_checks_exact_head_and_activation_under_lock --test-threads=1
$base = 'window::window_tabs_test::window_table_caption_test'
& $testExe --exact "${base}::explicit_v4_third_page_text_box_survives_forced_restart" --nocapture --test-threads=1
& $testExe --exact "${base}::draft_second_page_text_box_survives_forced_restart" --nocapture --test-threads=1
```

세 번째 쪽 Win32 표적은 수동 레코드 조작 대신 제품의 타이머를 기다린다. 두 형식에서 전용 PID를 강제 종료하고 일반 복구 확인창을 통해 쪽·소유·캐럿·선택과 원본 SHA-256을 확인한다. 외부 업무 디렉터리에 복사한 v3·v4 쌍은 선택 없이 열려야 하고, 기본 기록을 제거한 고아는 목록에 나타나지 않아야 한다.

세 검사는 각각 0.10초, 13.20초, 11.68초에 통과했다. GNU Rust 1.93.1에서 공식 엔진·의존성 캐시를 재사용하고 새 링크 전에 가용 메모리 2GiB 기준을 확인했다. 정규 바이너리와 격리 하니스를 순서대로 직접 빌드했다. 정규 바이너리 SHA-256은 `dcf9d5a8b7beea1afee27c9aa99b16e5df7411d14ae02376499511ed1e33c0d1`, Win32 하니스 SHA-256은 `949ba350fc9ab02f30e3d52b392a39f4047e70aa7b60b2206dcb66de79126237`이다. 정규 바이너리를 패키징하거나 실제 프로필로 실행하지 않았다.
