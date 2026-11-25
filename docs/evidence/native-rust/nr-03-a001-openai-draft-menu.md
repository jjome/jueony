# NR-03 A001 OpenAI 새 문서 본문 초안 메뉴

기준 `70f4c73f499842b3462e7d1936c6d77f0884ffa4`. 공식 준비 엔진 `2d33cc40da36477e` 256패치와 작업 04의 검증 캐시 및 같은 캐시용 작업 17의 OCR Windows 바인딩을 읽기 전용으로 사용했다. 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`이다.

일반 메뉴 1663 **OpenAI 새 문서 본문 초안…**은 현재 업무·채팅의 OpenAI gpt-4.1-mini 설정을 사용한다. 빈 입력란에 직접 작성한 요청을 기존 외부 전송 확인에서 승인한 뒤 N045의 `prompt` 분류로 검사한다. Wire에는 승인한 입력, 고정된 한 문단 응답 안내와 공급자 제어 필드만 넣는다. 현재 본문, 선택, 파일, 업무·채팅 내용 또는 도구 정의는 요청 자료로 읽거나 보내지 않는다. 이 명령은 채팅 모델 설정 및 대화 기록 쓰기를 생략한다.

응답은 완료된 assistant 메시지 한 개와 output_text 한 개가 필요하다. 빈 문단, 1,024자 초과, 제어 문자, Unicode 줄·문단 구분 및 개체 자리 표시를 거절한다. 전송 전에 캡처한 업무·채팅·리비전을 worker 시작과 편집 승인 앞뒤에 확인한다. 편집 승인에서 확인한 본문으로 제목 없는 별도 탭을 열고, 파일을 만들려면 사용자가 저장할 경로를 지정해야 한다.

## 재현 및 결과

로컬 로그 및 캐시 스크립트 위치는 `build/rhwp-wrap/n045-app/a001-menu`다. `build-metadata.ps1`는 Windows 일반 `main.rs`의 `rustc --emit=metadata`만 수행한다. `build-tests.ps1`와 `build-r10.ps1`는 같은 검증 엔진으로 표적을 링크한다. `run.ps1`은 아래 app 하니스 필터마다 폐기 프로필의 별도 프로세스를 시작한다.

```powershell
harness.exe --ignored a001_openai_menu_sends_only_approved_prompt_and_opens_an_approved_new_tab --nocapture --test-threads=1
harness.exe --ignored a001_approved_body_draft_opens_only_a_new_tab_in_both_formats --nocapture --test-threads=1
harness.exe win32_menu_ids_match_only_genuine_menu_commands --test-threads=1
r10.exe r10_context_permission_and_review_lifetime --nocapture
```

표준 Windows Cargo로 재현할 때 처음 두 필터는 `cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features model-loopback-tests,native-isolated-desktop-tests <필터> -- --ignored --nocapture --test-threads=1`로 실행할 수 있다. R10은 `--test native_r10_context_boundary r10_context_permission_and_review_lifetime` 표적이다.

- `metadata.log`에서 테스트 설정을 끈 일반 Win32 메타데이터 컴파일을 확인했다.
- `windows.log`에서 HWP/HWPX 각각 전송 동의 거절, N045 구성 거절, 줄바꿈, 도구가 섞인 스키마, worker 취소, 응답 대기 중 업무 세대 변경, 별도 편집 거절, 정상 적용·저장·재열기 8개 사례를 확인했다. 승인한 입력만 WinHTTP 루프백에 나타났다. 전송 거절과 정책 거절에서 localhost 연결을 시작하지 않았다. 기존 파일 바이트와 승인 전 기존 탭 리비전·본문, 정상 적용에서 새 탭의 제목 없는 상태와 저장한 정확한 본문을 확인했다.
- `internal.log`는 기존 A001 모달의 정확한 본문 표시와 모달이 열려 있을 때의 업무 변경 거절을 확인했다. 두 모달 표적을 한 프로세스에서 연속 실행했을 때 두 번째 테스트가 사례를 마친 후 공용 `CloseDesktop` 정리 단언에서 실패했다. 각각 독립 프로세스로 재실행해 통과했다. 최초 결과는 `windows-combined.log`와 `windows-combined.stderr.log`에 보존했다.
- `menu-ids.log`에서 메뉴 매핑 검사가 통과했다. 등록 diff에서 기존 1653–1662, OCR 및 인쇄 항목과 명령 분기에 변경이 없음을 확인했다. `r10.log`에서 권한 및 검토 수명 표적 1건을 확인했다.

파일 선택 창, 전체 제품 링크 및 실제 공급자 검증은 실행하지 않았다. 합성 키와 파일만 사용했다.
