# NR-17 자동 복구 폴더와 원자 게시 진단

기준 `9742ce727d5e4d9b1bddaf76f2a86d8f37e3b523`. [035377f54 격리 검증](nr-26-035377f54-windows-integration.md)은 HWP·HWPX의 타이머 게시와 하니스 소유 프로세스 강제 종료, 새 프로세스 복원을 확인했다. [8b7a97843 휴대용 키트](nr-25-8b7a9784-windows-kit.md)는 패키지 지문, 합성 양형식 CLI와 업무 내보내기 스모크다. 해당 키트에서 정규 설치와 타이머 강제 종료 복원은 이 근거에 포함되지 않는다.

[이전 설치판 G091](nr-25-5fc25ea0-installed-g091-timer.md)은 폐기 Known Folder에서 자동 복구 게시 실패를 관찰했다. 독립 MoveFileExW 대조는 오류 5였지만 당시 제품 내부 호출 코드는 확보되지 않았다. 이번 변경은 자동 복구 stderr에서 프로필 폴더 준비, 저장소 폴더 열기, 스테이징, 최종 게시와 그 밖의 저장소 오류를 구분한다. 단계, 오류 종류 및 raw OS 코드만 기록한다. 파일명·경로·복구 ID·문서명·내용은 포함하지 않는다. 기존 사용자 안내, 타이머 재시도와 선택 동반 파일 경계는 그대로다. 최종 게시 단계는 tempfile의 persist 호출을 가리키며 내부 Win32 API까지 계측하지 않는다.

## 합성 검증

준비 엔진 `2d33cc40da36477e`, 256패치, 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`. 작은 Windows GNU 하니스는 현재 복구 저장소와 진단 코드, 타이머의 타입 연결을 포함한다. 기존 편집기 라이브러리로 문서의 인코딩·재열기를 수행하며, 비공개 문서 ID는 단일 합성 문서에 한해 하니스 사본에서 연결했다. 제품 GUI 링크, 설치 및 레지스트리·ACL·실사용 프로필 변경은 없었다.

| 조건 | 진단 | 확인 |
| --- | --- | --- |
| 없는 합성 폴더 | Directory / NotFound / 2 | 실패, 경로 미출력 |
| 기존 HWP·HWPX 복구 파일을 읽기 전용으로 바꾼 뒤 교체 | Publish / PermissionDenied / 5 | 이전 바이트와 한 건의 ID 보존, 스테이징 정리 |
| 합성 읽기 전용 속성 해제 후 재시도 | 성공 | 같은 ID로 최신 복구본을 게시하고 재열기 |

`build/nr17-recovery-diagnostic/repro.ps1` 재현 및 실행 종료 0. 제품 라이브러리에 추가한 회귀는 다음 표적이다.

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --lib recovery::public_recovery_diagnostics_distinguish_directory_and_publish_failure -- --exact --nocapture
```

| `build/nr17-recovery-diagnostic` 산출물 | SHA-256 |
| --- | --- |
| `probe.exe` | `23242dd1fd0ba79fda2118546ee308162539be7910af3d0868e8a0b85b7b1a7c` |
| `probe.rs` | `076672342983048041694c0b06bf6924e2c3a195cf5f8176da96a77ccd9a887f` |
| `run.log` | `61cb99073ef8488ddc2f6b3fb2bb6281ffcb39a481d8675ed282148aa2b853b3` |

설치 환경의 실제 최초 노클로버 게시 원인과 새 GUI 타이머의 런타임 로그는 이번 합성 교체 실패와 별도이며 미검증이다.

## 8b7a97843 의존성 캐시의 일반 Windows 앱 타입 검사

후보 bba6ca391의 소스를 Windows GNU Rust 1.93.1, 8b7a97843 릴리스 영수증이 가리키는 기존 작업자 타깃에서 확인했다. Cargo.lock, 준비 엔진 및 경로 의존성 소스, Cargo 지문에 기록된 직접 의존성 해시를 대조했다. 새 라이브러리의 rustc --emit=metadata는 종료 0이었다. 그 rmeta를 직접 연결한 일반 앱 src/main.rs의 --emit=metadata도 종료 0이었다. 새 공개 진단을 사용하는 auto_recovery.rs가 일반 앱 구성에서 타입 검사됐다. 새 EXE나 GUI 링크는 없었다.

실행 증거는 앞의 공개 저장소 합성 시험이다. 폴더/최종 게시의 경로 없는 진단과 코드 2/5, 양형식의 기존 바이트 보존과 재시도를 실제 확인했다. 새 앱이 타이머에서 stderr를 출력하는지, 이전 설치 Known Folder에 어떤 오류가 발생하는지, 8b7a97843 휴대용 키트의 실제 재시작 복구는 이 후속 검사에서 실행하지 않았다.

| build/nr17-recovery-diagnostic/metadata-8b7a97843 산출물 | SHA-256 |
| --- | --- |
| library.log | dbad0b53b1892ea0136d136e1cf4fe1d6b0c2e0cedbd364a63fe11de8456240e |
| app.log | e68a92311cacdd45e8254e40277858bb6c3422a71fe18464a12cfa49de341cb1 |
| dependencies.log | a2010c83c8d7ade2ec3bf8bff784814a65f01ea9ecc7d659ac1cf722063159c4 |

읽기 전용 캐시 재현은 작업트리 루트에서 build/nr17-recovery-diagnostic/metadata-8b7a97843/repro.ps1을 실행한다.
