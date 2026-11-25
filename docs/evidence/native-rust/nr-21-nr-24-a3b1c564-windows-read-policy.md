# NR-21 N031/N032 · NR-24 N045 Windows 표적

검토 기준은 로컬 `a3b1c564223b8fbabe86bf54347937bd2af6b811`이다. 이미 링크된 읽기 전용 지정 EXE를 사용했다. 경로는 `C:/Users/jjome/.codex/worktrees/jueony-01-recovery/jueony/build/rhwp-wrap/package-27e4b1bc/target/x86_64-pc-windows-gnu/release/deps/jueony_editor_native-8c20d715f82e02ee.exe`이며 SHA-256 `cd1da4b43d74ec026043de7d237164f7ccc4c7c321385da38ebd7b370757d83b`를 일치 확인했다. Rust 컴파일과 링크는 실행하지 않았다.

## 실행과 범위

PowerShell에서 `--list`로 확인한 전체 모듈 경로를 각각 단독 프로세스에 넘겼다. 실행 플래그는 `--exact <전체 이름> --include-ignored --test-threads=1 --nocapture`다. `Join-Path`로 만든 시험별 폐기 경로를 TEMP·TMP·APPDATA·LOCALAPPDATA·USERPROFILE에 지정하고 기관 정책 환경 변수는 자식 프로세스에서 비웠다. 각 표적이 합성 자료와 테스트 설정을 구성한다. 숨김 실행 대조 뒤, `CreateProcessW`의 시작 데스크톱을 별도 비활성 Win32 데스크톱으로 지정해 여섯 표적을 재실행했다. 데스크톱 전환은 수행하지 않았다.

- N031은 실제 Win32 읽기 승인 및 결과 컨트롤과 양형식 원본·이력 보존을 확인한다. 인프로세스 합성 JSON으로 읽기를 구동하며 HTTP 전송 없이 실행한다. 구형 `9efc550d`의 승인 콜백·알림 근거와 달리 이번 EXE 로그에는 실제 승인·결과 버튼 검사가 나온다.
- N032 명시 재계획과 작업자 폴링은 양형식에서 각각 16개와 10개 합성 사례를 실행한다. 모델 왕복이 필요한 분기만 localhost WinHTTP를 사용한다. 정책·동의로 차단한 분기는 사용하지 않은 루프백 리스너를 확인한다.
- N032 일반 메뉴는 양형식 12개 사례에서 503 뒤 명시 재계획, 두 번째 503 종료, 별도 승인 거절, 재계획 정책 거절, 취소 및 오래된 선택을 확인했다. 전송은 합성 OpenAI localhost다.
- N045 메뉴는 합성 HWPX에서 정책 파일 누락·비정상, 미허용 모델·목적지·자료 분류 및 동의 취소의 미전송, 유효 정책과 정책 미설정에서 Gemini localhost 응답과 문서 보존을 확인했다.
- N045 인용 자료 표적은 첫 모델 요청 창을 관찰하지 못했다. 기대 모델 `synthetic-reference-policy`에 대해 관찰값 `None`이었고 `chat_model_win32_test.rs:130`에서 단언이 실패했다. 별도 폐기 프로필 재시도에서도 같았다. 해당 인용의 wire 도달, 인용만 전송하는 단언 및 다른 정책 시나리오는 이 실행으로 확인할 수 없다. 제품 결함 여부는 미확정이다.

운영 서버·키·사용자 문서와 실제 기관 정책은 사용하지 않았다. 기준 소스와 바이너리 대응은 전달된 EXE 및 해시에 근거한다.

## 비활성 데스크톱 실행 로그 SHA-256

로그와 래퍼는 전용 작업 트리의 `build/rhwp-wrap/n045-app/a3b1c564-read`에 있다. `desktop.ps1`이 `inactive-desktop/run.ps1`을 실행하며, 해당 하위 디렉터리에 `list.log`와 아래 개별 로그가 있다. 통합 `results.log` SHA-256은 `18be30b8b32c625561bbba13f5cf1737ed57f98c40b8b0a1b4f34b3ed2602591`이다.

```text
native_local_read_loop_uses_the_approved_active_document exit=0 stdout=2623A16A96B29817E4832CEC5D1B04FE4D4697363CC434A78B6C33162E01B359 stderr=E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855
n032_explicit_replan_uses_only_the_approved_local_span exit=0 stdout=F28446AF90EE6CCC31EEE8AE7C9A4912C59435E702BA86383BB8A7675FD0F652 stderr=E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855
n032_pending_worker_is_polled_without_waiting_in_the_foreground exit=0 stdout=751DD4D3633D21F46C4B497FF2C77E738D4C084881E3B013CD954C467C274880 stderr=E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855
n032_regular_menu_reads_and_replans_without_document_edits exit=0 stdout=3CCEB4B0EEA366EBAF3D7BE3A0D3DF7B4FD1FFC91144A9D152C25B4515D1861D stderr=E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855
native_institution_policy_guards_model_menu_dispatch exit=0 stdout=62DD28724BB7E94AE7C23DDFCE5DA35A57558974120096278F0F8D778D814110 stderr=E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855
native_reference_content_remains_data_under_institution_policy exit=101 stdout=28EC41F682C8BDEB0171394FD036FCAFD904091F6C433E7F09804A3D8D1CB2F1 stderr=6D8E03F13B231B245E14A3428CBFE5FD64E9612ACFD2B5C13D72ABA75FA1C15D
```
