# NR-21 G086 동의창 시험 프로필 회귀

기준 `acc51bb75cf8642527be88f2d8263fc783ff2320`. [A046 통합 기록](nr-13-a046-integration-9ca6fbed.md)의 기준·후보 로그는 모두 세 G086 표적에서 `observed=None`을 기록했다. 사용한 기능은 기존 합격 바이너리와 같은 `native-isolated-desktop-tests,model-loopback-tests`이고, 합성 모델 기대값은 양쪽 모두 `gpt-4.1-mini`다. A046 이전/이후 G086 메뉴와 합성 모델 주입은 동일했다.

기존 합격 실행은 폐기용 APPDATA·LOCALAPPDATA·TEMP/TMP를 지정했다. A046 실행은 USERPROFILE을 포함한 다섯 환경 변수를 모두 하나의 임시 폴더로 지정했다. 같은 배치로 `SHGetKnownFolderPath(FOLDERID_LocalAppData)`의 반환 여부만 검사하니 호출에 성공했지만 임시 폴더 밖을 반환했다. 실제 반환 경로와 그 내용은 기록하거나 열지 않았다. 환경 변수만으로는 `WorkspaceSession::model_context`가 사용할 프로필을 고정할 수 없다.

`chat_model_win32_test`의 `None`은 요청 창의 모델 제어를 관측하지 못했다는 뜻이다. 지원하지 않는 활성 업무 모델로 우선 설정될 때 메뉴는 의도적으로 창을 열기 전에 거절한다. 합성 업무에 다른 모델을 지정한 진단에서 그 분기를 확인했다. 이 진단 코드는 최종 변경에서 제외했다. 당시 계정의 실제 설정이나 세 실행에 유입된 값은 확인하지 않았다.

수정은 G086 Win32 하니스에만 있다. 전용 스레드에서 창을 만들기 전에 기존 프로필 시험 주입으로 폐기용 경로를 고정한다. 실제 제품의 우선 모델 선택, 전송 동의와 모델 이름 검사는 유지한다. 사용량 어댑터 `374cf003`은 별도 브랜치에 둔다.

Windows GNU Rust 1.93.1과 기존 255패치 엔진 캐시를 사용했다. 링크 스크립트와 출력은 `build/rhwp-wrap/n045-app/g086-consent-regression`에 있다. A046 실행과 같은 다섯 환경 변수 배치와 명시 폐기 프로필 주입에서 세 필터가 통과했다. 사용량 어댑터의 추가 빌드와 실제 공급자 호출은 실행하지 않았다.

```powershell
& $testBinary --ignored native_agent_candidate_menu_winhttp_roundtrip --nocapture --test-threads=1
& $testBinary --ignored native_agent_candidate_menu_delayed_document_identity --nocapture --test-threads=1
& $testBinary --ignored native_agent_candidate_menu_bounded_calls --nocapture --test-threads=1
```
