# NR-13 · G061 다른 용지의 문서에 쪽 본문 텍스트 삽입

기준 `9efc550d`. G060의 `preview_body_page_text_copy`와 `paste_body_page_text`를 공개 파일 포트에서 호출한다. 원본과 대상 모두 실제 합성 파일에서 열며, 원본은 세로 용지, 대상은 더 긴 용지·가로 방향·다른 왼쪽 여백과 기존 단색 배경을 사용한다. HWP에서 HWPX로, HWPX에서 HWP로 각각 원본 가운데 쪽의 텍스트를 대상 가운데 쪽의 문단 중간에 넣고 새 대상 파일에 저장한다.

삽입 캐럿의 UTF-8 위치와 물리 쪽 인덱스, 재열기 후 가운데 문단 텍스트, 대상의 용지·방향·여백·배경, 3쪽 및 첫·끝 쪽 전체 조판을 확인한다. 대상의 보호 앵커가 있는 문단은 미리보기에서 거절되고 재인코딩 바이트가 그대로여야 한다. 한 번의 Undo로 대상 문서의 기존 바이트를 복원하며, 원본의 모델 조판 및 인코딩과 두 입력 파일의 바이트 보존을 비교한다.

이 검증은 기존 쪽 경계를 유지한 텍스트 삽입에 해당한다. 원본 용지·쪽 나누기·그림·스타일의 복제와 다른 탭 사이 Win32 명령은 이번 범위 밖이다. G060 UI와 제품 동작은 수정하지 않았다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_body_page_text_copy -- --test-threads=1 --nocapture
```

준비 엔진 `51a97fdb577378f1`의 패치 이름·개수·SHA-256을 검증했다. 실제 빌드는 Windows GNU Rust 1.93.1 및 llvm-mingw로 현재 래퍼, 앱 라이브러리, 테스트를 직접 컴파일하고 읽기 전용 오프라인 의존성 캐시를 링크한다. 빌드 산출물·합성 프로필·로그는 `build/g061`에 둔다. 위 Cargo 명령은 재현용이다.

`build/g061/native_body_page_text_copy.exe --test-threads=1 --nocapture` 실행 결과 기존 G060과 새 G061 회귀가 모두 통과했다(2건, 실패 0, 11.82초). 실행 로그는 `build/g061/test.log`다. 전체 Cargo, Win32 메뉴, 외부 한글 검사는 이번에 실행하지 않았다.
