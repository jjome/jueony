# NR-04 현재 소스의 Windows 입력 확인

2026-11-30 KST에 main `ff9ce28da`의 현재 IME 파일 여섯 개를 SHA-256이 같은 격리 사본으로 빌드했다. 엔진 `31bb19ac601ef355`를 사용했다. 원래 작업트리 파일의 실행 전후 SHA-256은 모두 일치했다. 제품 소스 스냅샷은 별도 로컬 브랜치 `codex/nr04-ime-acceptance`의 `454dff6f1`에 보존했다.

- 실제 Microsoft 한국어 두벌식 TIP은 전용 데스크톱의 검증 창에서 HWP·HWPX 모두 종료 코드 0을 반환했다. 격리 창에 보내는 키로 조합·취소, 역방향 Unicode 선택, 한 번의 확정, 한영 전환, 셀 이동과 복귀, 저장·재열기 및 원본 보존을 확인했다.
- Windows TextStore, TSF, 실제 HWND의 조합과 문서·셀·탭 회귀 15건이 통과했다. 독립 클립보드는 일반 권한의 `CreateWindowStationW`가 `0x80070005`를 반환해 실제 교환 전에 중단됐다. 전용 실행기에 대한 Windows 관리자 실행 요청은 취소되어 관리자 테스트 프로세스가 시작되지 않았다. 일반 사용자 클립보드를 사용하지 않았다.
- 격리 빌드 소스를 제거했고 봉인 실행 파일과 원시 로그를 보존했다.

검증 작업트리의 `build/nr26/nr04-ime-snapshot`에 증거를 보존했다.

| 파일 | SHA-256 |
| --- | --- |
| 봉인 앱 | `c78caa3a33db815e7f5692c815b6dd9caa72a9546fdc119323adaa947edda974` |
| `microsoft-ime-launcher.log` | `b517c7d171187584ef41f6b5286efb5a50fc1a637b07e2cab41a0639d2019457` |
| `app/actual/results.json` | `d90db1d0f76bd62f3f5030f7faf5bd1153cb03c304b875db446f3f409950093f` |
| `original-after.json` | `7604c1b0b0223dea4085359ea543284badb84746d36a80c7f24fdcc1c6a80444` |
| `batch-receipt.json` | `b8047bfadf59f03356af614482c474cf0f34ae1a7334eaddff933382ee8bbf00` |
