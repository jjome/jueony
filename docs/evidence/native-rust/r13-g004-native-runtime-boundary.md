# R13/G004 Windows 네이티브 실행과 준비 엔진

고정 기준 `1fd5fe4f`에서 앱 및 래퍼의 Cargo.toml을 Windows `cargo metadata --format-version 1 --no-deps --locked --offline --manifest-path <Cargo.toml>`로 확인했다. 앱은 로컬 `rhwp-wrap`에 직접 의존하며 래퍼가 준비 경로의 rhwp 0.8.7을 `default-features = false`로 연결한다.

[GUI main](../../../apps/editor-native/src/main.rs)은 시작 인자를 검증하고 [Win32 창](../../../apps/editor-native/src/window.rs)의 `RegisterClassW`, `CreateWindowExW`, `GetMessageW` 경로로 진입한다. [렌더러](../../../apps/editor-native/src/render.rs)는 Direct2D를 사용한다. [CLI](../../../apps/editor-native/src/bin/jueony-doc.rs)는 앱 라이브러리의 `open`, `Jueony`와 공개 타입을 사용한다. [앱 공개 API](../../../apps/editor-native/src/lib.rs)는 앱의 문서 형식, 오류, 쪽 모델 및 일부 래퍼 값 타입을 노출한다. 내부 [RhwpWrap 어댑터](../../../apps/editor-native/src/adapters/rhwp_wrap.rs)가 문서 엔진 포트를 구현한다. [래퍼](../../../engine/rhwp-wrap/src/lib.rs)의 rhwp 구현 모듈은 비공개이며 일부 좁은 값 타입을 재노출한다.

직접 의존성과 실행 진입점 조사에서 WebView, iframe, WASM 번들 로딩 또는 private Studio 호출을 찾지 못했다. `jueony-webview-workspace-export`는 구형 JSON 내보내기 식별자이고, `apps/editor/src-tauri/src/storage.rs`는 공유 Rust 저장 소스다.

준비된 Task 17 `05d11836` Windows 바이너리의 보조 검증에서 GUI를 격리 Win32 데스크톱과 합성 프로필로 실행했다. 빈 창과 단일 파일 인자로 열린 `g070-equal-long-owned.hwpx`의 창 클래스가 모두 `JueonyNativeWindow`였고 정상 종료했다. CLI `inspect`는 HWPX 2쪽과 지정한 1쪽의 크기 및 표 개수를 반환했다. PE 검사에서 GUI와 CLI 서브시스템을 확인했다. GUI import에는 `user32.dll`, `d2d1.dll`, `dwrite.dll`이 있었고 두 바이너리에서 WebView, MSHTML, WASM, Studio import를 발견하지 않았다. 기준 커밋의 신규 PE 빌드와 설치는 이번에 실행하지 않았다.

```powershell
# $bin은 준비된 Windows 바이너리 폴더, $fixture는 합성 HWPX의 절대 경로
& "$bin/jueony-editor-native.exe"
& "$bin/jueony-editor-native.exe" $fixture
& "$bin/jueony-doc.exe" inspect $fixture 1
llvm-readobj --file-headers --coff-imports "$bin/jueony-editor-native.exe" "$bin/jueony-doc.exe"
```

## 준비 소스

기존 `Verify-NativeReleaseCheckpoint.ps1 -PrepareOnly`는 통제 복제본에서 첫 패치 이름, 개수, SHA-256의 각 불일치를 거절했다. 시험 후 매니페스트를 원래 바이트로 복원했다. 새 독립 도구는 두 준비 트리의 매니페스트를 고정 기준과 대조한 뒤 모든 준비 소스 상대 경로와 SHA-256을 비교한다. 알려진 루트 빌드 부산물과 이미 검증한 매니페스트를 파일 대조에서 제외한다. 재분석 지점을 거절하며 기준 트리의 신뢰성은 호출자가 보장한다. 기존 빌드·릴리스·설치 흐름은 변경하지 않았다.

```powershell
& scripts/Test-NativePreparedEngine.ps1 -PreparedEngine build/rhwp-wrap/pinned-rhwp -ReferenceEngine $trustedPrepared
& scripts/test-native-prepared-engine.ps1 -PreparedManifest "$trustedPrepared/.jueony-prepared.json" -OutputDirectory build/g004/controlled-new
```

별도 경로에 있던 준비 캐시 두 곳을 대조해 소스 ID `51a97fdb577378f1`, 패치 254개, 파일 2,117개를 확인했다. 기준 엔진을 새로 구성하는 검증은 이번에 실행하지 않았다. 통제 검사 8건에서 정상 대조, 패치 이름·개수·SHA·입력 ID 불일치, 매니페스트 유지 상태에서 소스 수정·삭제·추가의 각 결과를 확인했다. 로그는 `build/g004`의 `prepared.json`, `controlled.log`, `checkpoint-*.log`, `*-metadata.json`, `*-imports.txt`, `gui.log`, `cli-inspect.json`에 있다.

## Windows 준비 소스와 오프라인 키트 재검증

2026-11-26에 `ae782c0c842dfd6a7430da40e1c1f9b1180b74e2`의 앱·래퍼·엔진 패치·빌드 스크립트를 `git diff --exit-code HEAD -- <경로>`로 대조했다. Git의 줄바꿈 정규화가 적용된 비교에서 차이는 0건이었다. 현재 앱과 래퍼 트리 지문은 각각 `9321ea2aa324c965c6e0da8329692ece8f4b4409`, `ec43784339a6f347c200e048cbc5cd7fd5305844`다.

현재 작업 트리의 준비 엔진을 `c13a65cc5` 휴대용 키트 빌드가 사용한 별도 준비 트리와 대조했다. `Test-NativePreparedEngine.ps1`로 저장소의 실제 패치 이름·순서·바이트 해시 및 입력 ID를 두 트리와 대조하고, 매니페스트와 빌드 부산물을 제외한 구성 파일 **2,117개**의 상대 경로와 SHA-256이 일치함을 확인했다. 결과는 엔진 ID `2d33cc40da36477e`, 패치 **256개**, 종료 코드 `0`이었다.

`c13a65cc5a08d46ed35f73114405cd134faf329b` 키트의 빌드 스크립트는 링크 전에 해당 커밋과 제품 소스의 Git 정규화 비교를 통과해야 영수증을 쓴다. 해당 앱과 래퍼 트리 지문은 각각 `3fad3974a1db5dceffa4f9279420af93849d6c26`, `849ea4ad6ca9829e3a7d307be542e73138dd112d`다. `Package-NativeEditor.ps1 -VerifyDirectory`에 키트의 기대 매니페스트 SHA-256 `4dcc870a59c9162f2efddf6a139ff67ba3be47b7dc66be51be8d51a58c1aa0af`를 지정해 바이너리와 고지 파일의 크기·SHA-256을 다시 검사했고 종료 코드는 `0`이었다. [키트 빌드와 자산별 지문](nr-25-c13a65cc5-windows-kit.md)
