# NR-11 본문 문단 간격·들여쓰기와 기존 스타일 적용

기준 커밋은 `514ffa844fbbd5320f2db1056ce302f1ef319978`이다. 고정 엔진 기준 `1a76570e833917d15817415a53c09ad61ab3203f`와 준비 매니페스트 `1bf746d86ab660f6`의 패치 253개 SHA-256을 로컬 체크아웃과 대조한 뒤 준비 소스를 worktree 안에 복사했다.

## A030 문단 간격·들여쓰기

`Jueony::paragraph_geometry`와 `Jueony::set_paragraph_geometry`는 일반 본문 문단의 좌우 여백, 첫 줄 들여쓰기, 앞뒤 간격을 저장 단위로 읽고 쓴다. 음수 들여쓰기를 지원한다. 기존 정렬 변경과 같은 래퍼 검증을 거쳐 문단과 문서 리소스의 예상 밖 변경을 롤백한다.

## A039 기존 문단 스타일 적용

`Jueony::paragraph_style`과 `Jueony::set_paragraph_style`은 일반 본문 문단에서 문서 내부 스타일 ID로 조회 및 적용한다. 적용 시 엔진의 직접 문단·글자 서식 보존 규칙을 사용하고, 새 리소스 생성이나 예상 밖 문단 변경이 발생하면 롤백한다. 이 범위에서 개요 수준 재계산이 필요한 스타일은 거절될 수 있다.

## 표적 검사

`scripts/Build-RhwpWrap.ps1`에 지정된 Windows GNU 도구 환경에서 다음 명령을 실행한다. 준비 소스는 `build/rhwp-wrap/pinned-rhwp`에 둔다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target-dir build/rhwp-wrap/formatting-target --lib paragraph_alignment
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/formatting-target --test native_paragraph_geometry
```

래퍼 검사는 두 형식 저장·재열기와 체크포인트 복원을 다룬다. 편집기 검사는 오래된 버전 거절, 재적용 시 버전 유지, 이모지 범위에만 지정된 밑줄 보존, Undo/Redo를 다룬다. 실제 Windows 선택·캐럿 상태는 데스크톱 통합 검사에서 확인해야 한다.

준비된 Windows GNU 도구의 `rustc 1.93.1`로 현재 래퍼 테스트를 컴파일하고 기존 고정 엔진의 `librhwp.rlib`를 링크했다. `build/rhwp-wrap/formatting-wrapper-tests.exe paragraph_alignment --nocapture`는 5건 통과했다. 여기에는 간격·들여쓰기와 기존 스타일의 HWP/HWPX 재열기, 직접 밑줄 보존, 래퍼 체크포인트 복원이 포함된다.

같은 도구와 캐시로 현재 래퍼 및 편집기 라이브러리와 `native_paragraph_geometry.rs`를 컴파일했다. `build/rhwp-wrap/formatting-editor-tests.exe --nocapture`는 2건 통과했다. 문서 버전과 Undo/Redo 결과를 확인했다. 별도로 시작한 Cargo 검사 두 건은 캐시를 직접 사용한 표적 검사가 통과한 후 중단했다.

## A029·G113, A012, A017 엔진 단계 검사

[독립 검사 소스](nr-11-engine-formatting-probe.rs)를 준비된 Windows GNU 도구로 컴파일해 3건을 통과했다. HWP와 HWPX에서 한글·라틴 글꼴 선언과 글자 모양 참조, 시작 번호 2인 기본 문단 번호, 사용자 탭과 오른쪽 자동 탭을 재열기 후 비교했다. 탭의 오래된 변경 토큰 거절도 확인했다. 이 검사는 엔진을 호출하며 편집기 이력이나 UI 연결까지 검증하지 않는다.

아래 명령에서 `$deps`는 기존 Windows GNU Cargo 산출물의 `debug/deps`, `$hostDeps`는 호스트 산출물의 `debug/deps`, `$native`는 기존 네이티브 라이브러리의 Cargo 출력 경로를 가리키는 `-L native=...` 인수 배열이다.

```powershell
rustc --edition=2021 --test docs/evidence/native-rust/nr-11-engine-formatting-probe.rs --target x86_64-pc-windows-gnu -L "dependency=$deps" -L "dependency=$hostDeps" @native --extern "rhwp=$deps/librhwp.rlib" --extern "serde_json=$deps/libserde_json-4cdd4bf48b1a65c0.rlib" -C "linker=$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER" -C strip=debuginfo -o build/rhwp-wrap/formatting-engine-probe.exe
build/rhwp-wrap/formatting-engine-probe.exe --nocapture
```

## 스타일 가져오기 참조 검사

기존 WASM 패키지 `8205045129c13fc7`의 JS 및 WASM 파일 해시를 매니페스트와 대조했다. 현재 소스의 패치 해시와 세 항목이 달라 현 기준의 네이티브 검증에는 사용할 수 없다. 아래 Node 참조 검사는 기준 커밋에서 필요한 TypeScript 모듈과 현재 worktree의 npm 의존성이 없어 세 파일 모두 로드 단계에서 종료했다.

```powershell
node --test --test-concurrency=1 apps/editor/tests/style-transfer-n011-outline-binding.test.ts apps/editor/tests/style-package-character-border-n011.test.ts apps/editor/tests/style-gallery-portable-n013.test.ts
```

누락 경로는 `apps/editor/src/modules/document/public/style-package.ts`, `apps/editor/src/adapters/browser/style-gallery-profile.ts`, `@noble/hashes`다. 로그는 `build/rhwp-wrap/formatting-wasm-reference.tap`에 남겼다.

## 후속 검증 범위

- A029·G113은 언어별 글꼴 선언과 글자 모양 참조가 두 형식에서 재열기 후에도 일치해야 한다.
- A011–A015·A017은 엔진의 네이티브 번호·탭 명령을 래퍼와 편집기 이력에 연결하고, 정의 참조와 두 형식의 저장 결과를 비교해야 한다.
- N011은 웹의 portable v1 가져오기 계약과 일치하는 네이티브 구현이 필요하다. 이름 충돌, 글꼴과 탭 ID 재매핑, 다음 스타일 순환, 중간 실패 전체 롤백을 검증해야 한다.
- A030·A039 명령을 실제 UI에서 실행하려면 통합 쪽에서 대화상자를 열 때의 문서 버전과 선택을 보관하고 적용 직전에 재확인해야 한다. 메뉴·키 바인딩·특수 영역 적용과 G120 통합 검사는 별도다.
