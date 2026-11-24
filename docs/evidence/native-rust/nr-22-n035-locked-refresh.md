# NR-22 N035 · 연결 자료의 잠금·삭제와 업무 전환

기준 커밋은 837c95c2850e6506caef52c67934fed1a50001be이다. [정규 회귀 검사](../../../apps/editor-native/src/reference_native_selection.rs)는 합성 업무 두 개와 폐기 프로필을 만들고, 선택한 두 파일에 기존 전경 검색·증분 색인과 전송 승인 경계를 적용한다.

- HWP 파일을 수정하면 해당 인용만 바뀌고 HWPX 인용은 유지된다.
- HWP 파일에 Windows 공유 모드 0의 읽기 핸들을 열면 실제 오류 32가 발생한다. 검색은 잠긴 자료를 철회하고, 잠금 해제 뒤 새 인용을 발급한다. 파일을 삭제하면 미리보기와 선택이 다시 철회된다.
- 별도 저장소 인스턴스에서 확인 도중 다른 업무로 전환하면 승인 객체를 반환한 경우에도 자료 전송 데이터 생성이 중단된다. 이후 이전 업무의 검색은 파일을 읽기 전에 중단된다.

준비 엔진 51a97fdb577378f1과 Windows GNU 로컬 캐시를 사용한다. 별도 앱 설정이나 파일 감시기는 필요 없다.

```powershell
cargo test --release --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr22-n035-lock/cargo-target --bin jueony-editor-native reference_selection_dialog::native::tests -- --test-threads=1 --nocapture
```

2026-11-25 Windows GNU Rust 1.93.1에서 준비 엔진의 254개 패치 SHA-256을 체크아웃과 대조했다. 래퍼와 앱을 오프라인에서 다시 빌드하고 다음 명령을 실행했다.

    build/nr22-n035-lock/reference-window-tests.exe reference_selection_dialog::native::tests --test-threads=1 --nocapture

신규 1건과 기존 3건, 총 4건 통과. 실행 로그 build/nr22-n035-lock/test.log 의 SHA-256은 accc635112f27c3887ebfd971ca0cce542bfb975a959d00fae0763642b72cc71 이다. 검색과 승인 경계에서 회귀가 재현되지 않아 변경은 검사와 근거에 한정했다. Windows ACL 변경, 실제 창 조작, 백그라운드 감시, 외부 전송은 실행하지 않았다.
