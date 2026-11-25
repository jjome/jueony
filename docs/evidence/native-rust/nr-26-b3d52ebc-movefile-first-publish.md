# b3d52ebc 최초 게시의 Win32 호출 추적

기준 main `a3b1c564223b8fbabe86bf54347937bd2af6b811`. 진단 GUI는 제품 소스 `b3d52ebc01b7e73cd47c9a6aec125428bd99981a`의 별도 사본으로, 공식 GUI와 구별한다. 진단 GUI SHA-256은 `79443eeb0db3ff1fff32922c85bb49050fd99fcb071ad7c2a267904b4e75b24c`이다.

격리 lock에 등록한 tempfile 3.27.0의 원본 .crate SHA-256은 `32497e9a4c7b38532efcdebeef879707aa9f794296a4f0244f6f69e9bc8574bd`다. `tempfile-windows.diff` SHA-256은 `c553feaa7d88a0143ac5035b741c273d5916dc05981ed7df70520955643fdc86`이다. 최초 게시 실패 시 두 Win32 호출 중 해당 단계와 I/O 종류·원시 코드만 stderr에 추가했다. 호출과 플래그, 속성 복구 순서, 원래 반환 오류는 유지했다. 격리 `cargo metadata --offline --locked` 및 `cargo build --offline --locked --jobs 1 --release --target x86_64-pc-windows-gnu --bin jueony-editor-native` 종료 0, 빌드 실측 1369.09초.

N038 HWP·HWPX 승인 프로세스의 stderr 각 2–3행에서 `move-no-replace kind=PermissionDenied os=Some(5)` 직후 `macro-store: publish`의 같은 오류를 확인했다. `SetFileAttributesW(FILE_ATTRIBUTE_NORMAL)`를 통과했고 `MoveFileExW(..., 0)`가 접근 거부를 반환했다. 기록은 생성되지 않았고 재열기에서 원래 2×2 표가 유지됐다. 취소·승인·재열기 편집기 여덟 개 모두 종료 0, 원본·입력 사본·합성 업무 및 정의 지문 유지. 공식 설치본의 지문도 전후 일치했다.

전용 작업트리의 `build/n038-tempfile-win32-probe` 아래에 빌드, 계측 diff, 실행기와 원시 로그를 둔다. N038 실행기는 `run-n038-diagnostic.ps1`이며 기존 드라이버와 공식 CLI의 원래 위치를 사용한다.

| 로그 | SHA-256 |
| --- | --- |
| `n038-run.log` | `5b84dae88e03d89e3012f49cef24554c8630b5bd6a137f0574d4b43a639bc3d2` |
| `n038-stages.log` | `ff9db6ecd74f8070e057acf2730f21ed4b39f3bdb89d2f31afd92d67a1bc09d5` |
| `n038-run/source.hwp.17108.stderr.txt`, `n038-run/source.hwpx.18584.stderr.txt` 각각 | `96f8f1e36d4dc773d8d0e424c4fc396b5db77a149d497343383cbf6ff644ecd3` |

이 관찰은 Win32 API 실패 위치를 특정한다. Windows가 이름 변경을 거절한 권한 또는 정책의 구체적 원인은 미확정이다. N015·N016 교차 실행은 별도 폐기 프로필에서 확인한다.
