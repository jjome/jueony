# NR-22 N035 · 승인 연결 폴더의 변경 알림 포트

기준 `dbdc3d1a0834fe51b4855d5d6ff8556fedff3e82`. [독립 Win32 실험](nr-22-n035-observer-boundary.md)의 핸들 수명 문제를 제품의 작업자용 포트에서 분리한다.

`LinkedFolderObserver::open`은 현재 저장소의 업무, 리비전, 연결 승인과 기존 경로·재분석점 검사를 먼저 거친다. 하나의 직접 부모에 놓인 명시 선택 1~3개만 받는다. 기존 검증 핸들을 유지한 동안 별도 overlapped 디렉터리 핸들을 삭제 공유 포함으로 열고, 양쪽 파일 ID를 대조한 뒤 짧은 검증 핸들을 놓는다.

관찰 범위는 비재귀다. 수신 레코드의 경계를 검증하고 선택한 UTF-16 파일명과 일치한 경우만 세대 번호가 담긴 힌트를 반환한다. 파일명·파일 내용은 힌트에 포함되지 않는다. 반환 전에 현재 경로의 디렉터리 정체성과 업무 승인 범위를 다시 확인한다. 폐기할 때는 작업자에서 `CancelIoEx`와 완료 회수를 실행한 뒤 메모리를 해제한다. 빈 알림 배치나 오류는 호출자가 작업자를 폐기하고 기존 확인을 유지해야 하는 실패다.

이번 후보는 UI에서 생성하지 않는다. 기존 5초 타이머와 선택 원본의 파일 ID·SHA·64 MiB 단계별 예산·승인 재검증은 기존 진입으로 동작한다. 다음 UI 연결은 생성과 폐기를 작업자에 두고, 업무·채팅·세대를 현재 상태와 다시 대조한 힌트만 기존 확인 큐에 넣어야 한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib -- linked_observer --test-threads=1 --nocapture
```

Windows 제품 라이브러리 새 링크 1회, 알림 시험 2건 통과. 감시가 대기 중인 실제 폴더의 이름을 바꾸고 원래 경로에 다른 디렉터리를 넣었다. 기존 핸들에서 변경이 와도 게시가 거절됐다. 같은 크기·시각의 수정과 선택 파일 삭제는 힌트를 반환했다. 미선택 파일은 알림을 받았지만 힌트가 없었다. 옛 세대, 다른 업무, 연결 철회는 요청을 종료했고, 비어 있는 대기 읽기에서 `ERROR_OPERATION_ABORTED`를 확인했다. 같은 라이브러리에서 기존 조상 핸들·원본 ID/SHA 회귀 2건도 통과했다.

검색·작업자 소스가 같은 이전 바이너리 `ce4703395`에서 기존 메시지 큐·혼합 예산/갱신 회귀 2건을 재실행했다. 제품 창과 결합된 응답성, 알림 유실 뒤 타이머 전환은 미검증이다. 기본 타이머가 제품의 유일한 자동 갱신 진입으로 유지된다.

- `build/nr22-n035-observer-port/observer-port.log` SHA-256 `0a4f8c24b62bf96b07daf509577681a320c8fc91a84545518faf87d4dfca0a9a`
- `build/nr22-n035-observer-port/source-guards.log` SHA-256 `2c3797a2716eb0547e6bf5a30977f069f7dcf747aeea37a0d39640d658600823`
- `build/nr22-n035-observer-port/prior-worker.log` SHA-256 `b9e865b63952bca5be37f89120e1ede30d3c743170b173063dabd51cc0b3df38`
