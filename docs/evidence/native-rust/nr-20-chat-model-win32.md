# NR-20 채팅별 모델 선택 Win32 통합 후보

대상은 G078·R09이며 기준 main은 `0d3a8d4a`다. 활성 채팅이 있으면 일반 AI 명령은 채팅에 저장된 제공자와 모델을 불러온다. 제공자별 메뉴는 요청의 제공자를 명시적으로 선택한다. 다른 제공자를 선택하면 해당 채팅의 모델 입력을 비우고 새 값을 받는다. 활성 채팅이 없는 편집기 요청은 기존 세션 설정을 사용한다.

입력 및 기존 외부 전송 확인을 거친 뒤 `ChatModelContext`가 대화상자를 열기 전 리비전으로 모델을 저장한다. 전송 작업을 만들기 직전 최신 스냅샷의 리비전, 활성 채팅, 제공자와 모델을 다시 확인한다. 확인에 실패하면 새 모델로 요청을 자동 전송하지 않고 업무를 다시 읽으라는 상태를 표시한다. 응답 기록은 전송과 같은 채팅 및 최종 검증 리비전에 묶인다.

## 합성 Win32 재현

고정 엔진과 Windows GNU 컴파일러를 준비한 후 Windows 데스크톱에서 실행한다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/nr20-target --target x86_64-pc-windows-gnu --bin jueony-editor-native chat_record -- --include-ignored --test-threads=1
```

테스트는 실제 Win32 소유 창과 입력·외부 전송 확인 대화상자를 사용한다. 임시 업무 저장소에서 두 채팅의 Gemini와 Claude 선택을 번갈아 기록하고 복원한다. 확인 대화상자가 열린 동안 별도 저장소 인스턴스에서 Gemini 모델을 교체하면 이전 요청을 거부하고 새 저장값을 유지한다. 성공 경로는 앱의 실제 작업자 스레드에서 로컬 더미 제공자를 실행한다. 외부 연결 및 사용자 자격증명 조회는 필요하지 않다.

Windows GNU 1.93.1의 위 Cargo 명령은 2개 통과, 0개 실패였다. `build/rhwp-wrap/nr20-win32-cargo.log` SHA-256은 `b5ebdfb2943f7d85415809b3e6e5c1f90e10b958205fc703899f78658bc5e1f7`이다. 동일 소스의 데스크톱 테스트를 별도 `rustc --test` 빌드에서도 실행해 2개 통과를 확인했다. 이 테스트는 Window가 호출하는 대화상자, 저장소 검사와 작업자를 연결한다. 편집기 전체의 메뉴 클릭과 실제 제공자 호출은 검증 범위에 포함되지 않았다.
