# G034 시작 보기 백업 승인과 파일 교체

고정 기준은 `725395e14d0e083b0660f5aed023305e5c3c6ef2`다. 이전 구현은 파일 대화상자에서 절대 경로만 받고, 가져오기에서 그 경로를 다시 열었다. 설정 대상의 개정 비교는 있었지만 선택한 입력 파일을 그 사이에 고정하지 않았다.

시작 보기 가져오기는 기존 파일 대화상자의 `OnFileOk`에서 승인 경로를 열고 최대 513바이트를 확보한다. 읽기 공유만 허용하는 핸들은 적용 종료까지 유지한다. 대화상자의 최종 경로가 승인 경로와 일치해야 확보한 바이트를 해석한다. 경로를 다시 열지 않으므로 SHA 또는 파일 ID를 새 경로와 비교하는 단계가 필요 없다. 승인이 없거나 캡처와 최종 경로가 일치하지 않으면 설정을 저장하지 않는다. 대상 쪽 개정 비교와 JSON 검증은 기존 경계를 사용한다.

실제 Win32 파일 대화상자에서 합성 A를 승인한 직후 별도 프로세스가 같은 파일의 바이트를 덮어쓰거나 같은 경로를 정상 B 또는 미지원 버전으로 교체하려 시도한다. 파일을 잡은 동안 Windows가 두 작업을 막으며, 적용값은 승인한 A다. 열린 합성 HWP의 현재 보기와 원본, A 및 교체 시도에 사용한 B 파일을 대조한다. 이후 원본 경로 이름을 바꿀 수 있어 승인 핸들이 해제됐음을 확인한다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g111/target --features native-isolated-desktop-tests --bin jueony-editor-native startup_view -- --nocapture
```

기존 준비 엔진 `51a97fdb577378f1`을 사용했다. `TEMP`와 `TMP`는 `build/g034-race/profiles`로 격리했다. 운영 데이터와 실제 사용자 프로필은 사용하지 않았다.

Windows GNU 오프라인 Win32 필터 4건이 통과했다. 기존 취소·손상·다른 버전·재시작 회귀와 새 경쟁 재현이 포함된다. 첫 실행에서 덮어쓰기는 공유 위반으로 막혔고, 이름 교체는 테스트가 예상한 공유 위반 대신 접근 거부를 반환했다. 두 거절을 구분해 검사하고 Win32 콜백 밖에서 자식 실행 결과를 단언하도록 테스트를 고친 뒤 통과했다. 최종 로그는 `build/g034-race/ui-final.log`다. 네트워크 공유 및 클라우드 공급자는 검증하지 않았다.
