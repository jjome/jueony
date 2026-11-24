# N045 기관 허용 서버 정책 포트

기준 `ad0da2bb` · NR-25 / NR-24

기관 배포 호출자가 신뢰된 로컬 파일을 열고 `InstitutionalPolicy::read`에 전달한다. 로드에 실패하면 해당 관리 경로의 전송을 중지한다. 정책은 버전 1 JSON이며, 예시의 모델 이름은 합성 값이다.

```json
{
  "version": 1,
  "rules": [{
    "provider": "open_ai",
    "model": "synthetic",
    "destination": "https://api.openai.com/v1/responses",
    "uploads": ["prompt", "selected_body"]
  }]
}
```

공급자 값은 `open_ai`, `anthropic`, `gemini`, `hyper_clova`다. 자료 분류는 `prompt`, `selected_body`, `reference_excerpt`다. 빈 규칙은 전체 거절이다. 정책의 주소는 모델의 기존 공식 HTTPS 주소와 정확히 일치해야 한다. 별칭, 임의 호스트와 주소 변형은 구성 오류로 거절한다.

관리 호출자는 전송 검토에 실제로 표시된 주소와 기존 모델 승인, 자료 출처로 판단한 본문 포함 여부를 `InstitutionalPolicy::generate`에 넘긴다. 참고 인용이 있으면 포트에서 인용 분류도 검사하고 기존 인용의 모델·목적지 검증을 거친다. 정책은 허용 공급자, 모델, 목적지 및 모든 자료 분류를 검사한 뒤에만 고정 제공자 어댑터를 구동한다. 리디렉션은 첫 요청의 응답으로만 알 수 있으므로, WinHTTP의 기존 정책으로 리디렉션 대상에 후속 요청을 보내기 전에 차단한다.

이 포트는 명시적으로 관리 호출에 적용한다. 앱 설정 화면, 구조화 재작성, 기관 정책 파일 배포·파일 권한, 자료 민감도 자동 분류와 오프라인 자산 배포는 후속 통합 범위다. 실제 기관 환경에서는 승인된 정책 파일과 운영 주체, 적합한 모델·API 권한, 공식 호스트의 DNS·직접 HTTPS 443·TLS 및 DLP 조건이 필요하다. 실제 키와 기관 정책은 시험에 사용하지 않는다.

## 검증

Windows GNU `rustc --test`에서 실제 정책 모듈을 합성 제공자와 컴파일해 2개 테스트가 통과했다. 잘못된 JSON, 과대 구성, 비공식·변형 주소, 같은 주소의 미등록 모델, 승인 누락 및 본문 분류 위반을 거절했고 승인된 프롬프트만 합성 어댑터에 전달했다. 로컬 하니스와 로그는 `build/rhwp-wrap/n045-policy`에 있으며 `policy-isolated.log` SHA-256은 `d87d8483e5b3597d8163e4d3d3462eb9875d159d30266c33e29ed3a1b3aaf594`다.

기준의 `WINHTTP_OPTION_REDIRECT_POLICY_NEVER`와 공식 목적지 계산을 소스로 확인했다. 앱 라이브러리와 기존 루프백 리디렉션 시험의 재실행은 이 작업에서 완료하지 못했다. 재사용한 준비 엔진 아티팩트에 현재 래퍼의 `reuse_cached_page_render_tree`가 없어 컴파일이 중단됐으며 오류는 `wrapper-fast.log`에 있다. 기준에 맞는 고정 엔진을 준비하면 다음 두 필터로 실제 라이브러리를 검증할 수 있다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/n045-target --lib institutional_policy
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/n045-target --lib --features model-loopback-tests redirects_are_blocked_and_http_failures_do_not_expose_body_text -- --ignored
```

## 13:29 기본 앱 연결

기준 `07540ef3`을 병합했다. 기관 실행 환경은 `JUEONY_INSTITUTION_POLICY`에 읽기 전용으로 관리되는 정책 파일의 절대 경로를 지정한다. 미설정이면 기존 앱 흐름을 사용한다. 값이 비었거나 상대 경로이거나 읽기 또는 검증에 실패하면 요청을 중지한다.

공통 메뉴 전송 경계는 기존 모델·목적지 확인 뒤, 키 저장과 업무 상태 갱신 및 워커 시작 전에 파일을 다시 읽고 판단한다. 일반 질문에는 `prompt`, 선택 본문 재작성에는 `selected_body`, PDF·DOCX·XLSX 등 참고 자료가 있으면 `reference_excerpt` 허용이 추가로 필요하다. 공급자별 원래 요청 형식, 모델·공식 주소, 자료 승인, 자격 증명 경로와 WinHTTP의 리디렉션 차단을 그대로 사용한다. 정책 파일의 신뢰 및 보호는 배포 관리자가 제공해야 한다.

기준에 대응하는 기존 준비 엔진 소스 ID `51a97fdb577378f1`과 254개 패치 지문을 검증했다. 주 체크아웃의 준비 캐시는 이전 소스 ID였으므로, 동일 기준을 이미 사용한 다른 로컬 작업 트리의 캐시를 읽기 전용으로 재사용했다. 준비 매니페스트 SHA-256은 `257dce029a660b5349844b5831c5ebdbc6892c6e895764647a9047b38ca35e97`이다.

`build/rhwp-wrap/n045-app`에서 Windows GNU의 `relink.ps1`과 `verify.ps1 -Loopback`을 실행했다. 정책 단위 검사 2개와 WinHTTP 루프백 검사 2개가 통과했다. 읽을 수 없는 정책, 잘못된 구성, 빈 허용 목록 및 허용되지 않은 본문·참고 분류는 루프백 리스너에 연결하지 않았다. 미설정과 명시 허용에서는 같은 합성 모델 ID·프롬프트와 응답을 확인했다. 기존 네 공급자의 리디렉션 차단 회귀도 통과했다. `unit.log` SHA-256은 `f5b00f6631febd881ab563d9289a3680e3c996e591464d7609ec31c73174412e`, `loopback.log`는 `5affcf8f41a11ab5a9fd0976eb5d054a90d07be6eaa050b1523bd08cdbb265e9`다.

`check-app.ps1`로 기본 Windows 앱의 `rustc --emit metadata` 컴파일을 확인했다. 앱 모달의 대화형 재검증과 실제 기관 환경은 이 실행에서 다루지 않았다. 로컬 기관 정책과 합성 키만 사용했으며 외부 API 요청은 없었다.

## 13:49 공유 Window 및 구형 매크로 결합

main `57ebe781`을 병합한 결합 커밋은 `3ba74c98583051d3a9e23f8eb7da05810535f6ec`다. Win32 표적은 실제 공용 Window의 메뉴·전송 확인·워커·WinHTTP 경로를 사용한다. 정책 설정은 테스트 스레드에만 주입하며 실제 구성 경로와 사용자 설정을 변경하지 않는다. 앱의 정책 로더에는 임시 디렉터리의 절대 경로를 넘긴다.

유효한 프롬프트 전용 정책과 미설정은 같은 합성 Gemini 모델·프롬프트·응답을 확인한다. 없는 파일, 잘못된 형식, 불허 모델, 불허 선택 본문 및 전송 확인 거절에서는 워커가 시작되지 않고 루프백 리스너에도 연결되지 않아야 한다. 원본 파일과 본문 선택도 검사한다. 구형 매크로 검사는 같은 바이너리에서 별도 비활성 데스크톱을 사용한다. 실제 API 및 기관 환경은 미실행이다.

`pwsh -File build/rhwp-wrap/n045-app/build-window-policy.ps1`로 준비 엔진을 재사용해 테스트 바이너리를 다시 빌드했다. `pwsh -File build/rhwp-wrap/n045-app/run-window-policy.ps1`로 정책 메뉴 1개와 구형 매크로 1개가 통과했다. 정책은 허용·미설정 2건과 거절 5건, 매크로는 HWP·HWPX 미리보기·취소·적용·저장·재열기를 다뤘다. 정책의 참고 인용 분류 거절은 앞선 실제 WinHTTP 표적에서 검사했으며 이 Win32 메뉴 표적의 불허 자료는 선택 본문이다.

| 로그 | SHA-256 |
| --- | --- |
| `build/rhwp-wrap/n045-app/policy-win32.log` | `b6d66c807e4cd2eaa85cdd2626dde0830a38dfa366b3d6dd2dbf3216535ca174` |
| `build/rhwp-wrap/n045-app/macro-win32.log` | `ff55ac5dad365934151e9e26a4c30c4c664fd86dc3330591cea746b4a85890cb` |

## 14:09 문서 탭 Session 결합 및 release 빌드

문서 탭 Session `07fc0d5e`와 기존 구형 매크로를 포함하는 기준 `4c376492`를 병합했다. 합류 커밋은 `566a06fd835e4aab71654ea24a277767d39c5b30`이다. 정책 검사는 기존 전송 모달의 명시 승인 이후, 자격 증명 저장·참고 자료 승인·업무 상태 확정·워커 시작 전에 유지된다.

앞선 `build-window-policy.ps1`과 `run-window-policy.ps1`을 재실행했고, 동일 바이너리에서 `native_document_tabs_isolate_document_state`를 별도 비활성 데스크톱에서 실행했다. 허용·미설정·거절과 거절 시 worker 및 루프백 무연결, 양형식 구형 매크로, 문서 탭 Session의 문서 상태 분리가 모두 통과했다. 실제 외부망은 사용하지 않았다.

`pwsh -File build/rhwp-wrap/n045-app/build-release.ps1`로 테스트 기능 없이 Windows GNU 일반 앱을 `opt-level=3`으로 링크했다. `llvm-objdump -p`에서 x86-64 Windows GUI와 WinHTTP 의존성을 확인했다. 준비 래퍼·의존성 아티팩트를 재사용한 로컬 release 빌드다. 일반 release 실행 파일의 대화형 실행·설치 및 실제 기관 환경은 미실행이다. 동작 검증은 위 비활성 Win32 바이너리가 담당했다.

| `build/rhwp-wrap/n045-app` 산출물 | SHA-256 |
| --- | --- |
| `policy-win32.log` | `440c5ce04cfb41a31087d1d6cd5d0e30c8a50d67993fb7d70871e2a135e64aff` |
| `macro-win32.log` | `373f714373f6c1bcc927f7b06f781b9396ec4a746a611c2b65bf333cefa26ba9` |
| `tabs-4c-win32.log` | `cd1af35de33922ebfd89e35a28c8e3149e6562362e8aee694d43b04f69141d4d` |
| `jueony-editor-release.exe` | `e9f2fa4734fb31cddab34d4c598811d425c1054b1d41f2327dbc64f12b688150` |
