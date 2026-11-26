# NR-26 40차 Windows 통합 검수

기준 `86d532ed8`. N029 `44ce6afff 22bc22079`, R10 `c9989bd93`, G038 `e01cdc7b 66f94f89 e84db2280`, N005 `ba688ad7f 971db0a20`, G021 `f06fd1e75`, R11 `69ad2b389 5bbdc1aa9`, R14 `0ea287c10`, R05 적응 `b59b00568 cca4a5f26 fbdf6b667 aec8a128a`를 순서대로 적용했다. 구형 R05 및 매크로 별칭 후보는 적용하지 않았다.

N005 두 커밋이 4축 기존 시료의 래퍼와 충돌했다. 8축·200위치 가드, 확대 행·열의 기존 보존 검사, 펼친 경계 회귀의 Undo/Redo를 유지했다. 초기 후보 `6ec86d5b25fbb5ab66dd03a910d48570fc6d9db0`의 일반 타입은 0, 격리 타입은 운영자가 중단했고 링크는 미시작이다. 초기 충돌 해결에서 HWP 단일 축 5~8의 `grid_covers` 조건이 `== 3`으로 남아 있었음을 확인했다. 원 후보의 `>= 3` 한 줄을 복원하고 `ba688ad7f^`→`971db0a20`의 N005 앱·엔진 6개 경로가 `971db0a20`과 전부 바이트 일치하는지 재대조했다. 원래 캐시를 복원한 뒤 초기 로그와 스냅샷을 별도 보존했다.

최종 실행 소스는 `06ddd06947d95a3b01185ac6e62f894bafe4213b`, 트리 `e4d1216d550ea05c72c8621d639160c9f1b7b479`, 아카이브 SHA-256 `112b334c8359aeab273aa896348822a2eb3eca14b622b86af10671946814f732`. 공식 257 `ccf528d99a449241` 준비 매니페스트 SHA-256 `51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390`. 메뉴 ID 296개 중복 0. 새 읽기 전용 꼬리말 HWP SHA-256 `e7ee312cf3f3ab7d4b635f6ec57d03a38270e167f14c7a232e11b29fb6564137`, HWPX `95d0a8f1e7b56f453bc8cc8c7ab3343670bccf56b2cb24c8b0119bf3b3cbc048`. 39차 결과와 공식 ZIP 세 개, 초기 40차 로그를 포함해 2207개를 보존 입력에 기록했다.

`build/nr26/batch40-guard-fixed/run-core-approved.ps1 -IsolatedSlotConfirmed` 및 `run-file.ps1`. Windows GNU, `--release --locked --offline --jobs 1`. 앱은 `native-isolated-desktop-tests,model-loopback-tests`와 단일 저메모리 링크, R10 외부는 기본 기능을 사용했다. 별도 폐기 프로필에서 `--list`로 등록을 확인하고 정확히 한 건씩 실행한다. 운영 설치·프로필, 실계정과 물리 장치는 사용하지 않는다.

## 최종 실행 결과

일반·격리 Windows GNU 타입과 격리 앱 단일 링크는 모두 종료 0. 격리 앱 EXE의 표적 16개를 등록 FQN으로 각각 한 건씩 실행했다. Win32와 앱 단위 시험 합계 **15/16 통과**, 드라이버 종료 1. 기본 라이브러리 5/5, 기본 R10 외부 1/1, 공식 257 래퍼 2/2가 모두 통과했다.

| 범위 | 결과 |
| --- | --- |
| N029 A033 승인과 행 높이 비교 출력 | 격리 앱 EXE 2/2. UI 모듈을 R10 외부 하니스에 추가하지 않았다 |
| R10 합성 OpenAI 재작성 및 외부 권한·검토 수명 | 격리 1/1과 기본 외부 1/1. 최초 39차 하니스 컴파일 오류를 해소한 소스에서 실제 실행 |
| G038 직속 꼬리말 및 머리말·각주 대조 | 양형식 6/6 |
| G021 문단 간격 단축키, R11 동명 행 및 단위 대조 | 3/3 |
| N005 HWPX 5×5와 HWP/HWPX 4×4 | 3/3 |
| N005 HWP 5×5 | 101. 적용·저장·재열기 후 `window_agent_subdivision_wire_test.rs:775`의 표 높이 `f64` 정확 비교에서 230.42666666666665와 230.42666666666668 DIP 차이. 나머지 후속 단언 미확인 |
| N005 공식 257 래퍼 | 2/2. 5~8축 확장 조합·범위 밖·200 위치 초과, 원본 보존 |
| R14 plaintext 거절·DPAPI 합성 대조 | 기본 라이브러리 2/2 |
| R05 복구 게시 fence | 기본 라이브러리 3/3. 펜스 없는 인벤토리 경계 재현, 대기 create/update 차단, 단일 합성 store의 검증/불확실 쓰기. 보호 전환 UI 연결은 미실행 |

별도 래퍼 `--manifest-path engine/rhwp-wrap/Cargo.toml --lib` 빌드는 공식 257 그래프에서 6분 4초, 이후 정확 2건은 각 한 건만 실행했다. 전후 2207개 보존 경로와 SHA-256, 읽기 전용 시료 14개는 차이 0이다. 한글 2024, 실계정, 물리 장치와 운영 설치는 미실행이다.

| build/nr26/batch40-guard-fixed 파일 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | efe53bca8312830dfc4caca4e4359a8585e59ec5512330e8010ad602ef5999f1 |
| optional-default-lib.exe | 4b483fcb79f8c061fd6531f98eeaa9eea335018a3058b610913dee60677f69f6 |
| optional-default-r10.exe | a2aa57bbae61565665d758688801f95ae256afb450c09b0b7c6a1c6bb258b067 |
| optional-wrapper.exe | de4570ec88f06fa4f51aa012dbc552442b912a13d67fbb89f5231890b52a75bc |
| app-results.json (FQN, 종료 코드, 출력 지문) | d46fe15fa9b367f8da47300192e39b54683c212e382ab90d681daa71cb7cdb6c |
| non-app-results.json (FQN, 종료 코드, 출력 지문) | f986b898e1322d16bc0aa2345182dc52082c7826a9b4383dd88f947dd74c8666 |
| approved-hwnd/native_openai_n005_hwp_5x5.stderr.log | bc95d9fe8c4775debd9016474a39833b107992a6714453381984adbca912f2c5 |
