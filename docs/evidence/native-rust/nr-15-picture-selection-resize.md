# NR-15 본문 PNG 선택과 크기 변경

대상은 B038, B065, B178의 본문 최상위 인라인 정적 PNG다. wrapper의 `Page::picture_at`은 페이지 DIP 좌표를 `PictureAddress`로 변환한다. 겹친 그림은 페이지의 그림 목록에서 나중에 그린 그림을 선택한다. 주소는 현재 문단의 컨트롤 인덱스이므로 통합 코드에서 문서나 레이아웃이 바뀐 뒤 다시 조회해야 한다.

`Document::resize_inline_png`은 HWPUNIT 너비·높이를 사용한다. 외부 그림, 캡션이 있는 그림, 잠기거나 크기가 보호된 그림은 지원 범위에서 제외한다. 원본 구역 스트림을 안전하게 재생성할 수 있는지 확인하고, 수정 후 문서 자원·다른 구역·본문 구조·변경된 그림의 배치를 검사한다. 수정 후 검사가 실패하면 엔진 스냅샷에서 복원한다.

## 재현

준비된 엔진 매니페스트 SHA-256은 `817cd1afbe95a30a4190b9587476966120e989e0e82e358b43140f3ef3766bbe`다. `Build-DocumentEngine.ps1`의 기준 커밋·패치 목록과 해시·빌드 스크립트 해시로 계산한 소스 ID를 확인한 뒤 이 worktree의 `build/rhwp-wrap/pinned-rhwp`에 복사했다.

원래 작업 폴더의 `.tools`에 있는 Rust 1.93.1 Windows GNU 툴체인, Cargo 캐시, LLVM-MinGW를 사용한다. 도구 환경 변수는 `scripts/Build-RhwpWrap.ps1`의 Windows GNU 구성을 따른다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --test pictures
git diff --check
```

준비 매니페스트와 일치하는 기존 `verification-wrapper-test.json`과 Windows GNU 아티팩트를 사용해 `rustc --test`로 표적 테스트 2건을 실행했다. 두 형식에서 PNG를 삽입해 저장하고 재열어 선택했다. 크기 변경 후 같은 형식으로 저장·재열기하여 원본 PNG 바이트, 천연 픽셀 크기, 바뀐 물리 크기와 페이지 크기, 주변 본문·문자 서식을 확인했다. 잘못된 크기가 두 형식의 출력을 바꾸지 않는지 검사했다.

캐시 재사용 시 원래 작업 폴더의 `build/rhwp-wrap/target`에서 `debug/deps`와 `x86_64-pc-windows-gnu/debug/deps`를 `rustc -L dependency=…`에 지정한다. `librhwp.rlib`과 PNG 0.18.1의 rlib를 `--extern`으로 지정해 현재 wrapper를 먼저 빌드한 다음 `tests/pictures.rs`에 `--test`를 적용한다. LLVM-MinGW 링크에는 `-C link-arg=-lucrt`를 추가했다.

통합에서는 페이지 좌표를 wrapper에 전달하고, 선택 시점의 문서 리비전을 확인한 뒤 너비·높이 명령을 호출한다. 창의 선택 표시, 드래그 핸들, 메뉴, 실행 취소 및 실제 한글 앱 비교는 통합 검증이 필요하다.
