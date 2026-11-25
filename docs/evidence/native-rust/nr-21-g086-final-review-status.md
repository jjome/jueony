# NR-21 G086 진행과 최종 편집 결정

기준 `b2bf80f4cc842bf464d9eda10b7645e2a1b79eed`. 상태 줄의 시작한 호출 수와 공급자가 유효한 사용량을 보고한 호출 수를 별도로 표시한다. 세 번을 승인한 실행의 두 번째 요청이 시작됐더라도 첫 응답만 토큰을 보고했다면 `2/3회 시작 · 공급자 사용량 보고 1회`다. 수신 전 실패와 취소의 사용량을 추정하지 않는다.

메모리 요약에서 모델 생성의 종료 이유와 최종 편집 결정을 분리했다. 수렴은 모델 생성의 결과이며 사용자 거절을 덮어쓰지 않는다. 최종 취소는 기존 적용 취소 안내와 함께 취소로 남는다. 최종 승인은 적용 메시지가 큐에 들어갔을 때 승인으로 남고 화면은 적용 대기 상태를 알린다. 실제 적용 성공은 기존 큐의 성공 안내가 처리한다. 기록 저장과 운영 호출을 추가하지 않았다.

업무 관리 대화상자에서 활성 업무·채팅이 달라지면 기존 후보 작업을 취소하고 진행 표시를 지운다. 탭 변경은 기존 대상 재검사를 사용한다. 합성 검수는 정규 G086 메뉴에서 WinHTTP 응답을 지연시키고 두 형식의 탭 전환과 업무 변경 알림 진입점을 별도로 구동한다. 업무 관리 대화상자에서 전환 조작을 자동 구동하는 시험은 포함하지 않는다.

정식 255패치 엔진 `14adbbf83c779371`의 Windows GNU 캐시와 폐기용 문서·프로필을 사용한다. 로그와 링크 스크립트는 `build/rhwp-wrap/n045-app/g086-final-status`에 있다.

```powershell
& $testBinary --ignored native_agent_candidate_menu_bounded_calls --nocapture --test-threads=1
cargo check --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native
```

일반 Cargo 검사와 양형식 localhost 30개 사례가 통과했다. 호출 진척 수와 별도의 사용량 보고 문구, 승인·취소 후 상태 줄과 메모리 결정, 탭 및 업무 변경에서 이전 진행 상태 억제를 확인했다. 로그는 `status.log`, `cargo-check.log`다.
