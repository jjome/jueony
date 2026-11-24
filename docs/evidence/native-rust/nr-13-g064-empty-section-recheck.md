# NR-13 · G064 빈 본문 구역 삭제 재검수

기준은 `a9741abaf109d03f29804e6949d8295a74478a87`이다. 기존 `Jueony::can_remove_empty_section`과 `Jueony::remove_empty_section` 공개 포트를 검증한다. 새 명령이나 편집 동작은 추가하지 않았다.

대상은 기본 서식의 빈 문단 하나를 소유하는 가로쓰기 한 단의 독립 중간 구역이다. 정확한 본문 문단·바이트와 문서 리비전이 필요하다. 래퍼는 일치하는 앞뒤 구역 정의와 엔진의 전용 삭제 계획을 확인한다. 기존 구역 합치기와 별개로 적용하며 삭제 뒤 새 인덱스의 뒤 구역 첫 문단으로 캐럿을 옮긴다.

같은 합성 구성을 HWP와 HWPX로 열어 빈 중간 구역의 캐럿과 클릭 소유를 확인한다. 삭제 결과를 디스크에 저장하고 공개 파일 포트로 재열어 3쪽이 2쪽으로 줄고 앞뒤 용지 설정과 전체 페이지 레이아웃이 유지되는지 대조한다. Undo 한 번으로 삭제 전 바이트를 복원하고 추가 Undo가 없음을 확인한다. Redo를 통해 삭제본을 다시 비교한다. 거절 사례에는 첫·마지막 구역, 유일한 빈 구역, 잘못된 위치, 오래된 버전, 다른 용지, 배경 자원, 상속 머리말, 책갈피 앵커, 다단이 포함된다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g064/target --test native_remove_empty_section
```

준비 엔진 `51a97fdb577378f1`의 패치 254개 SHA-256을 검사한다. Rust 1.93.1 Windows GNU와 llvm-mingw를 사용한다. 이번에는 공개 앱 포트에서 검증하며 격리 Win32 메뉴와 독립 한글 앱은 다시 실행하지 않았다. Agent 외부 연결과 G040은 범위 밖이다.

Windows 실행은 준비 캐시의 의존성 rlib로 현재 래퍼와 앱 소스를 차례로 `rustc` 컴파일한 뒤 `build/g064/native-remove-empty-section.exe --nocapture`로 확인했다. 한 테스트 안의 HWP 및 HWPX 경로가 모두 통과했다. 결과는 `build/g064/current-test.log`에 있다. 위 Cargo 명령은 재현용이며 별도 전체 의존성 빌드는 직접 검증 통과 후 종료했다.
