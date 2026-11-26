# NR-21 N031 · 현재 쪽 배치 증거와 결과의 일회성 연결

기준 `78f05856bdc04ed420bf28417e8347e1db46c765`. 기존 G125 메뉴가 한 쪽의 표 셀 넘침 경고 한 건을 추출하고, 도구 선언 없이 숫자 주소·좌표를 전송하는 경로를 사용한다. 이번 변경은 전송 전과 결과 확인 앞뒤에 탭·편집기·문서 리비전·쪽, 저장 원본 경로/지문, 업무·채팅 세대를 확인한다. 결과 확인은 범위를 다시 계산하지 않는다. 전송 승인에 사용한 모델 및 목적지는 해당 요청에만 사용하고 업무 채팅의 설정과 기록에는 쓰지 않는다.

배치 응답은 한 메시지의 한 텍스트 항목과 최대 1,024 Unicode 스칼라의 한 줄만 허용한다. 거절, 도구 호출, JSON/코드 모양 텍스트, 중복 메시지, 길이 초과는 결과를 열거나 재시도하지 않고 종료한다.

합성 서버는 실제 요청에서 숫자 페이지·표·셀을 파싱하여 그 값으로 응답 문구를 만든다. 실제 결과 창에서 그 문구를 대조한다. 경고 추출 횟수, 서버 연결, 결과 확인/표시 수를 기록하며 같은 완료 메시지를 두 번 전달한다. 문서 리비전, 직렬화한 문서, 원본 파일 바이트와 Undo 유무를 대조한다.

```powershell
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --no-run --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
# 격리 프로필에서 위 명령이 출력한 실행 파일 사용
& $testExe --ignored --test-threads=1 --nocapture g125_regular_menu_sends_only_current_table_geometry
& $testExe --test-threads=1 --nocapture g125_agent_current_page_lookup_does_not_edit
```

고정 엔진 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 가용 메모리 3,508,457,472바이트에서 시작한 오프라인 단일 Windows 빌드는 3분 10초에 완료됐다. 격리 HWND/localhost 표적 1건(4.99초) 및 엔진 조회 경계 1건(1.34초)이 통과했다.

- HWP·HWPX 각각 전송 동의 거절에서 연결 0건이었다. 동의한 12개 시나리오는 배치 조회 1회와 localhost 요청 1회씩이었다. 정상 응답만 모의 서버가 실제로 받은 배치 주소로 만든 결과를 한 번 표시했다.
- 표시 취소, 페이지·탭·업무·원본 변경, 응답 전 취소, 도구 호출, 도구 모양 텍스트, 중복 메시지, 1,025자 응답 및 거절은 결과 0건이었다. 완료 메시지 재전달에서도 추가 조회나 전송은 없었다.
- 숫자 배치 정보의 구조를 확인했고 문서 본문·파일 경로·도구 선언은 전송되지 않았다. 문서 리비전·직렬화 내용·원본 바이트가 유지됐고 Undo 항목은 없었다. 설치 키트와 실제 공급자는 실행하지 않았다.

- `build/nr21-n031-layout/build.log` SHA-256 `f8bc7482e782c79c02ac467c3b7d2db9a1e36edc306b65578587aec5b4e4555d`
- `build/nr21-n031-layout/run.log` SHA-256 `d92c5cfd878e7aafe00c4ed01001d769ccc145d83e8622ecbedbdb6ae18ac864`
- `build/nr21-n031-layout/local.log` SHA-256 `2b60a2559b0a9fca21782ef22f418ef411faedbf31f20360a9fe9eb636990354`
