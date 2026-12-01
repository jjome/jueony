# NR-04 독립 프로세스 간 클립보드 검수

2026-11-30 KST에 사용자 승인 후 전용 실행기로 관리자 권한 시험을 재실행했다. 소스는 `codex/nr04-ime-acceptance`의 `454dff6f1`, 봉인 앱 SHA-256은 `c78caa3a33db815e7f5692c815b6dd9caa72a9546fdc119323adaa947edda974`다.

`window::body_span_paste_test::private_clipboard::native_private_clipboard_roundtrip`이 종료 코드 0을 반환했다. HWP·HWPX 각각에서 별도 Windows 스테이션의 두 프로세스 간 교환, 본문·셀 붙여넣기, 유니코드 복사, 유니코드·HTML 잘라내기, Undo, 원본 보존을 확인했다. 사용자 스테이션의 클립보드에 접근하지 않았다.

| 증거 | SHA-256 |
| --- | --- |
| 관리자 재실행 영수증 | `26aaa42443bad1f6d8b4b86fa74ff975b0d4e97a3a9066609afba69e4d1119ff` |
| 시험 결과 | `48fc2f1e6de34b3fbdc6a0d3a3d637f8f7dfafab56b8cbff1582b208025994d6` |
| 표준 출력 | `460e0575a977b218d57dd61ecf04cfa79cdd072c75221fa37479d8bf8a783d58` |

검증 파일은 로컬 `build/nr26/native-integration/b227-nr0405/clipboard/clipboard-actual-29cc8b2defb743d09c32c2a3b0ddb3a5`에 보존했다.
