# NR-14 B077 본문 누름틀 동일 값 검증

기준은 `a5accd6818c1192a895b07d2a7edf018080821b1`이다. 단순 본문 누름틀의 기존 값과 입력이 같아도 제어문자/UTF-16 오프셋 스트림과 문자 모양 매핑의 유효성을 검사한다. 유효한 동일 값은 변경 없음으로 처리하며, 손상된 스트림은 `UnsupportedContent`를 반환하고 기존 상태를 보존한다.

준비 엔진 `2d33cc40da36477e`의 256개 패치 해시를 대조했다. Windows GNU Rust 1.93.1과 기존 오프라인 캐시를 사용해 래퍼 시험 하니스만 직접 링크했다. `build/rhwp-wrap/nr14-b077-a5accd68/args.txt`에 rustc 인수를 보관했다. `LIBRARY_PATH`는 같은 Rust 도구 모음의 `lib/rustlib/x86_64-pc-windows-gnu/lib/self-contained`를 가리킨다.

`b077.exe rhwp::fields::tests::body_input_field_value_preserves_identity_and_surrounding_text --exact --nocapture` 종료 0, 1 통과, 124 필터, 0.57초. 한 시험 안의 HWP/HWPX 반복에서 Unicode 편집·동일 값·비우기, 동형식 재열기·주소·이름·주변 텍스트, 잘못된 입력·대상, 체크포인트 복원 이후 손상된 오프셋과 중첩 거절을 확인했다. 손상된 오프셋은 재열기 뒤 인메모리에서 주입했고, 거절 직후 오프셋 보존을 단언했다. 원시 `test.log` SHA-256 `65f6f6826024ae874b41dcb82dd967a7a259df16b693e78682096b40d1524e52`.

앱 Undo와 Win32/한글 앱 검수는 실행하지 않았다. 복합 필드 편집 범위는 확장하지 않았다.
