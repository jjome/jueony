# NR-21 A004 본문 범위 삭제 검증

기준은 `62f0c52af28fbc4e73b4b080a58c8b64e01e0910`이다. 네이티브 편집기의 기존 재작성 메뉴에서 OpenAI Responses 형식의 `replace_body_text`에 `{"slot":0,"replacement":""}`를 반환하면, 단일 본문 문단 안에서 캡처한 UTF-8 선택 범위를 삭제할 수 있다. 공급자는 슬롯만 지정한다. 바이트 오프셋과 문단은 편집기가 캡처한다. 별도 `delete_body_text` wire 명령이나 파일 삭제 기능을 추가하지 않았다.

## 비활성 Win32와 로컬 WinHTTP

임시 HWP 및 HWPX를 실제 앱 메뉴로 열고 `앞지울말뒤`에서 `지울말`만 선택했다. 편집 가능한 요청 모달에 삭제 지시를 입력하고 전송을 승인했다. 합성 WinHTTP 서버는 `127.0.0.1`에만 바인딩했다. 검토 모달의 두 입력란에 `원본 UTF-8 3–12 · 삭제 (3 → 0자)`가 표시되고 삭제 전 화면에만 선택 텍스트가 있는 것을 확인했다.

| 사례 | HWP 및 HWPX 결과 |
| --- | --- |
| 전송 미승인 | worker 미시작, 문서·Undo 보존 |
| 편집 미승인 | 적용 메시지 없음, 문서·Undo 보존 |
| 범위 밖 슬롯 1 | 적용 메시지 없음, 문서·Undo 보존 |
| 응답에 잘못된 UTF-8 바이트 | 적용 메시지 없음, 문서·Undo 보존 |
| 승인 직후 사용자 편집 | 예약된 삭제 거절, 사용자 편집만 Undo |
| 명시적 편집 승인 | 승인 직후에도 문서 유지. 적용 메시지 처리 시 같은 형식 사본 인코딩·편집·저장·재열기 검사를 통과한 후 `앞뒤`로 변경. Undo 한 번으로 복구 |

모든 사례에서 열린 파일의 디스크 바이트는 그대로였다. 기존 단위 검증 20건으로 UTF-8 코드포인트를 가르는 바이트 범위, 표 앵커 보호, 사본 검사 실패, 문서·리비전 변경 거절을 확인했다. 표 앵커와 잘못된 문서 바이트 경계는 엔진·승인 경계 단위 검사이며, 잘못된 응답 인코딩은 WinHTTP를 거친 별도 앱 검사다.

## 재현 및 결과

준비된 rhwp 매니페스트의 기준 커밋은 `1a76570e833917d15817415a53c09ad61ab3203f`이며, 기록된 패치 254개의 이름과 SHA-256을 기준 worktree의 패치와 대조했다. 캐시된 Windows GNU 의존성을 재사용하고 `model-loopback-tests`, `native-isolated-desktop-tests`를 켜서 앱 테스트 바이너리를 빌드했다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/a004-target'
cargo test --offline -p jueony-editor-native --features model-loopback-tests,native-isolated-desktop-tests native_openai_body_range_deletion -- --ignored --nocapture
cargo test --offline -p jueony-editor-native --features model-loopback-tests,native-isolated-desktop-tests agent_review::tests:: -- --nocapture
```

실제 실행은 해당 플래그로 Windows Rust 1.93.1의 `rustc --test`로 빌드한 `build/rhwp-wrap/n045-app/a004-tests.exe`에 동일한 테스트 필터를 전달했다. 실행 프로세스에서 기관 정책 환경 변수는 제거했고 테스트는 합성 키 및 임시 디렉터리를 사용했다.

| 시험 | 결과 | 로컬 로그 및 SHA-256 |
| --- | --- | --- |
| `native_openai_body_range_deletion --ignored --nocapture` | 1건 통과, 두 파일 형식의 12개 사례 | `build/rhwp-wrap/n045-app/a004-app.log` · `a349bfa1cbd2930da03b6a85023b991e1900732de8a565c9058cd384f164d768` |
| `agent_review::tests:: --nocapture` | 20건 통과 | `build/rhwp-wrap/n045-app/a004-guards.log` · `b0deaf7adadb54f626b7a889e1d03f89ff95c25b11f17066d598141a8b61b97c` |

실제 모델의 지시 해석, 기관망, 한글 제품에서의 비교, 다른 공급자의 삭제 응답, 여러 문단 및 복합 구조에서의 삭제는 이 검증 범위 밖이다.
