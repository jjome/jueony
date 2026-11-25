# N035 HWPX 단일 연결 파일 자동 갱신

근거 기준 `ccc441c858b5f34dce58ffc094429b1b0a69ab22`. 검증 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, 엔진 `2d33cc40da36477e`(256패치). 기존 17번 설치 위치의 매니페스트·엔진 출처·실행 파일 세 개와 35d8c0c0 시료 101·202·303의 SHA-256을 이전 근거와 대조했다. [설치 파일 지문](nr-25-26b3b61d-installed-section-consent.md) · [HWPX 시료 지문과 실행 명령](nr-25-35d8c0c0-installed-n035-auto-refresh.md)

같은 `Verify-NativeInstalledLocalMenuEntry.ps1` 명령에 26b3b61d 고정 소스의 `test-native-editor-portable-install.ps1`을 `-PortableTestHelper`로 지정했다. `-Documents`는 HWPX 101, `-RefreshDocuments`는 HWPX 202·303이다. 새 폐기 Known Folder에 업무·채팅·연결 문서를 각 하나만 만들었다.

실제 선택 창에서 `갱신근거`를 한 번 수동 검색해 원문 `갱신근거 수량 101`을 읽었다. 같은 연결 파일의 바이트를 두 번 교체하자 이전 미리보기가 무효화되고 읽기 전용 원문이 202(10,230ms), 303(10,029ms)으로 자동 갱신됐다. 검색을 다시 실행하거나 타이머 메시지를 보내지 않았다.

인용 승인 전에 취소했고 모델 요청이나 키 입력 창이 관찰되지 않았다. 편집기와 검증 명령은 종료 코드 0을 반환했다. 최초 원본, 편집기 작업 사본, 두 갱신 시료 및 합성 업무 상태의 SHA-256이 유지됐고, 연결 파일은 최종 303 판본과 일치했다. 외부 호출·패킷 계측, 복수 문서 및 업무 전환은 이번 검사에 포함하지 않았다.

실행 로그는 `build/n035-hwpx-26b3b61d/installed.log`이며 SHA-256은 `6061d7a3b87ed3ee51402d6c7e4109ef125b49338f06d59179362db1f295c948`이다. 같은 제품의 HWP 결과는 별도 기록에 있다. [HWP 검증 근거](nr-25-26b3b61d-installed-n035-hwp-auto-refresh.md)
