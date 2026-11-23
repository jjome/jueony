# NR-26 ae5f0b50 통합 체크포인트

작업 17 · 2026-11-24 · Windows x64 GNU · Rust 1.93.1

감독자가 지정한 기준은 `ae5f0b50d89c8f80c8902c86b8455b1add5eabd2`다. `git archive`의 커밋 ID를 확인하고 `build/task17/ae5f0b50/source`에 풀었다. 소스 아카이브 SHA-256은 `76e07fb05903394b1460b88326945fa7e63dc11bc12b95e9eeda7936cda82c1e`다. 캐시를 만든 기준 `514ffa844fbbd5320f2db1056ce302f1ef319978`과 비교하여 앱·래퍼 잠금 파일, 준비 스크립트, 엔진 패치가 동일함을 확인했다. 캐시 엔진은 `1a76570e833917d15817415a53c09ad61ab3203f`, 소스 ID `1bf746d86ab660f6`, 패치 253개다.

[검수 빌드 스크립트](../../../scripts/Build-NativeCheckpointProbe.ps1)는 작업 17의 Windows GNU 개발 캐시에서 엔진과 의존성을 읽고, 아카이브에서 래퍼·편집기 라이브러리·CLI·표적 테스트 실행 파일을 직접 컴파일한다. 작업 트리의 독립 경로에 출력과 테스트 임시 파일을 기록한다. 도구와 직접 링크한 라이브러리의 지문은 `build/task17/ae5f0b50/exact/build-input-sha256.json`에 있다. 이전 `8130bd3d` 패키지의 CLI는 비교 기준에 해당한다. 이번 체크포인트 검사는 아카이브에서 빌드한 CLI로 실행했다.

## 재현

```powershell
$sha = 'ae5f0b50d89c8f80c8902c86b8455b1add5eabd2'
$source = (New-Item -Type Directory build/task17/ae5f0b50/source -Force).FullName
git archive -o "$source/checkpoint.tar" $sha apps/editor-native engine/rhwp-wrap apps/editor/src-tauri/src/storage.rs
cmd /d /c "git get-tar-commit-id < `"$source/checkpoint.tar`""
tar -xf "$source/checkpoint.tar" -C $source
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory $source `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory build/task17/ae5f0b50/exact
```

`$rustToolchain`에는 Windows GNU Rust 1.93.1의 루트, `$mingwBin`에는 준비된 LLVM MinGW 20261117의 `bin`을 지정한다. 캐시 디렉터리는 [이전 작성 예제](nr-08-nr-26-authoring-pair.md)의 Cargo 개발 타깃이다. 증거 실행에서는 `CARGO_PROFILE_DEV_DEBUG=0`으로 만들었다.

[기존 코퍼스의 검수 절차](nr-26-checkpoint-corpus.md)에서 CLI를 이 빌드 산출물로, SHA-256을 빌드 완료 시 기록한 값으로 지정한다. 입력은 그 절차에서 만든 8개 파일을 사용한다.

## 코퍼스

`Verify-NativeReleaseCorpus.ps1`은 HWP·HWPX 8개 입력에서 `AUTOMATED_PASS`였다. 빈 문서·표·그림·머리말과 제목 첫 줄 24pt 이동을 확인했다. 8개 원본과 출력 PDF 각각의 SHA-256이 이전 `8130bd3d` 결과와 같았고, 기존 PDF 경로로의 중복 출력도 모두 거절됐다.

| 증거 | SHA-256 |
| --- | --- |
| `build/task17/ae5f0b50/exact/jueony-doc.exe` | `8f692ca3ac00a9df48f33ccc4537edee365450f7d742bbd49b4ebe1d5fc41c3d` |
| `build/task17/ae5f0b50/exact/build-input-sha256.json` | `1290b155ca7573b4a0d9171266aa17ec5058c70876c029bd0270ec8d5af0ea78` |
| `build/task17/ae5f0b50/corpus/release-corpus.json` | `1822abbc558ba9631d187735df311203c9d74347bb67dbe03bdcd77d8aed726e` |

## 통합 변경의 표적 검사

아래 실행 파일은 `build/task17/ae5f0b50/exact`에 있다. 각각 표에 있는 필터와 `--test-threads=1`을 전달하고, `TEMP`와 `TMP`는 해당 경로의 `tmp`로 지정했다.

| 범위 | 실행 파일과 필터 | 결과 | 로그 |
| --- | --- | --- | --- |
| 문서 탭 | `editor-app-tests.exe document_tabs::tests::` | 3건 통과. 안정 ID와 이름 경계, 중복 거절, 잘못된 소유 창 거절 | `tabs-model.log` |
| 다문단 붙여넣기 | `editor-app-tests.exe selection::tests::` | 5건 통과. 역방향 선택, UTF-8 경계, 붙여넣기 입력과 후행 개행 | `paste-selection.log` |
| 다문단 붙여넣기 | `editor-lib-tests.exe body_paste` | 1건 통과. 역방향 선택 교체와 실행 취소·다시 실행 | `paste-document.log` |
| 다문단 붙여넣기 | `wrapper-tests.exe body_paste` | 1건 통과. 늦은 검증 실패 뒤 롤백과 두 형식 저장 보존 | `paste-wrapper.log` |
| 탭별 보기 저장 | `editor-lib-tests.exe view_preferences::` | 상위 테스트 6건과 그중 한 테스트가 실행한 별도 프로세스 1건 통과. 업무·파일별 스크롤·역방향 선택의 재시작 복원과 오래된 리비전의 덮어쓰기 거절 | `view-store.log` |

실제 앱 창의 탭 전환, Windows 클립보드 붙여넣기, 탭별 보기 복원과 화면 읽기·IME는 `NOT_RUN`이다. 실제 한글 2024, 물리 프린터, 외부 Agent 서비스, 오프라인 클린 설치 및 최종 출시 판정도 `NOT_RUN`을 유지한다.
