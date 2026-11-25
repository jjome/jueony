# G079 제공자별 저장 모델 키 삭제

기준 `d65914531fb1d20dea7ba95c06dd57f797852eb8`. AI 메뉴의 1804–1807로 OpenAI, Claude, Gemini, HyperCLOVA X를 각각 선택한다. 삭제 확인에는 제공자와 Windows 프로필 범위를 표시하며 기본 버튼은 아니요다. 진행 중인 AI 요청이나 편집 검토가 있으면 해당 상태를 유지하고 삭제를 보류한다. 확인 이후에도 같은 조건을 확인하며, 이미 열린 앱 모달에는 중첩 진입하지 않는다.

키를 읽거나 복호화하지 않고, 확인을 받은 후에만 기존 프로필 위치를 해석하고 선택 슬롯에 `CredentialStore::delete`를 호출한다. 취소, 저장 키 없음, 삭제 실패는 별도 안내를 표시한다. 삭제 성공 시 해당 제공자의 메모리 내 최근 요청 캐시도 제거한다. 이 캐시에 있던 비채팅 모델 추천값도 함께 비워진다. 기존 업무 채팅 모델·기록 및 다른 제공자의 키나 캐시는 건드리지 않는다. 삭제 메뉴에서 네트워크 요청을 시작하는 경로가 없다.

## 검증

Windows GNU Rust 1.93.1과 기존 공식 256패치 캐시로 변경된 일반 앱 `src/main.rs`의 `rustc --emit=metadata`가 종료 0이었다. 기존 합성 DPAPI 하니스에서 저장 모듈 8건이 통과했다. 저장 모듈 소스가 하니스 기준 `6f4e55d3`부터 변경되지 않았음을 Git으로 대조했다. 삭제 대상 격리, 키가 없을 때 반환값, 슬롯의 잘못된 파일, 타 제공자 보호를 검사한 저장 모듈 근거다. 제품 확인창 버튼 조작과 진행 중 요청·검토, 채팅 상태 보존은 소스로 확인했다. 대화형 메뉴, 앱 링크, 운영 프로필, 실제 키, 외부 연결은 미실행이다.

```powershell
& ./build/g079-delete/metadata.ps1
$p = (New-Item -ItemType Directory -Force build/g079-delete/profile).FullName
$env:TEMP = $p
$env:TMP = $p
$env:APPDATA = $p
$env:LOCALAPPDATA = $p
& ./build/nr20-blank/runtime-tests.exe 'model_runtime::model_credentials::tests::' --test-threads=1
```

로그는 `build/g079-delete/`에 있다. `metadata.log` SHA-256 `a76a6ffd79cebaed8d97fbc3d2bab13097c2924f374fbe67c9bacacec9db2ae6`. `dpapi.log` SHA-256 `aec9895230a28f074c832989c44beede39b31175ebdea6a9cf47e3eaa6232a05`.

## 저장 파일이 없는 경우와 Win32 회귀

후속 변경은 삭제 확인 후 저장 파일 유무와 관계없이 선택한 제공자의 이 창 세션 캐시를 비운다. 저장 파일이 이미 삭제된 경우와 처음부터 세션만 사용한 경우를 같은 정책으로 처리하며, 세션만 지웠는지 저장 키도 지웠는지 결과를 구별한다. 취소하거나 저장소 오류가 나면 캐시를 유지한다. 활성 IME 조합 중에는 확인창을 열지 않으며, 확인 직후에도 조합과 요청·편집 검토 상태를 확인한다.

`window_provider_credential_test::saved_key_menu_keeps_other_provider_and_pending_request`는 일반 메뉴의 확인·거절, 저장과 세션 동시 삭제, 세션 전용 키, 파일 선삭제, 양쪽 모두 없음, 잘못된 슬롯으로 인한 실패, 다른 제공자 슬롯과 선택 유지 및 요청 중 차단을 검사한다. 파일은 테스트 스레드 전용 폐기 프로필을 사용한다. 진행 중 요청은 채널에서 대기하는 로컬 가짜 제공자이며 네트워크를 구현하지 않는다.

`build/g079-delete/tests-metadata.ps1`로 시험 기능 라이브러리를 준비한 뒤 `tests-recheck.ps1`로 `rustc --test --emit=metadata`를 실행했다. 최종 로그는 `build/g079-delete/tests-final.log`다. 신규 Win32 시험 EXE 링크와 실제 대화상자 조작, IME 재현은 후속 범위다.
최종 시험 메타데이터 검사는 종료 코드 0이었다. 로그 SHA-256 a79bbd6709a0bfe4a17ab9fb4dad6ca7ab74ea96d24aae1a3da3a48374c59e6f.

삭제 회귀는 전용 스레드의 `SetThreadDesktop` 성공을 먼저 확인한 뒤 창을 생성한다. 확인창 응답은 테스트 HWND가 직접 소유하고 제목이 정확히 일치하는 팝업으로 제한한다. 5초가 지나면 일치하는 팝업에 아니요를 보내거나 격리된 테스트 스레드에 종료 메시지를 게시한다. 어느 경우에도 만료된 응답은 승인하지 않으며, 응답 플래그가 남아 테스트가 실패한다. 제품 삭제 경로는 사용자의 명시적인 예 응답을 요구한다.
격리 보호 적용 후 같은 메타데이터 타입 검사는 종료 코드 0이었다. 로그 build/g079-delete/tests-desktop-isolation.log, SHA-256 a79bbd6709a0bfe4a17ab9fb4dad6ca7ab74ea96d24aae1a3da3a48374c59e6f.
