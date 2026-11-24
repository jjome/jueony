# NR-13 · G055 내장 RGB PNG 배경 포트

기준은 `35045e6c`다. `Jueony::set_section_png_background(version, section, bytes, sha256)`는 호출자가 승인한 바이트와 SHA-256을 받는다. 선택한 구역의 첫 쪽에 가운데 배치하는 한 종류만 적용한다. 입력은 1 MiB 이하, 최대 512×512의 정적 8비트 RGB PNG이며 저장 이름이나 확장자만으로 판정하지 않는다. 파일 경로, URL, 외부 참조, 다른 형식과 애니메이션을 받는 포트는 없다.

현재 배경이 없는 단순 가로쓰기 한 단 구역에서 동작한다. 단색·그러데이션·다른 그림, 외부 링크형 자산, 복합 원본은 교체하지 않는다. 기존 자원·이웃 구역·테두리 설정을 보존한다. 같은 내장 PNG를 다시 적용하면 무변경이다. 원본 형식으로 다시 인코딩해 파일 손실 보고와 내장 자산 SHA-256을 검사한 뒤 변경을 확정한다. 저장 전·재열기·렌더 자산을 대조하며 실패하면 체크포인트로 되돌린다.

| 형식 | 확인 범위 |
| --- | --- |
| HWP5 | 합성 문서의 내장 PNG 레코드, 가운데 배치, 첫 쪽 플래그와 재열기 SHA-256. |
| HWPX | 같은 좁은 배치와 HWPX 내장 PNG 재열기 SHA-256. |
| 다른 배치 | 비율 유지·늘이기·타일, 효과, 외부 연결은 두 형식 모두 포트에서 제공하지 않는다. 이 범위의 성공을 다른 모드나 형식 변환 지원으로 확대하지 않는다. |

native 편집 및 Host 포트까지 연결했다. Win32 파일 선택기와 Direct2D 화면 배경은 이번 범위 밖이며, 실제 렌더 검증은 고정 엔진의 페이지 렌더 트리와 SVG에서 수행했다. 호출자가 실제 파일 선택을 제공할 경우 승인된 로컬 읽기는 호출 경계에서 결정해야 한다.

## Windows 실측

Rust 1.93.1 Windows GNU에서 대상 래퍼·편집기와 테스트를 직접 빌드했다. 기존 고정 의존성은 읽기 전용으로 재사용했다.

- `wrapper-tests.exe first_page_png_digest --test-threads=1` 통과. 두 형식의 SHA·재열기, 첫 쪽 렌더 노드와 SVG, 이후 쪽과 이웃의 불변, 잘못된 SHA·URL 모양 입력·다단·기존 그림 덮어쓰기 거절 및 바이트 복원.
- `domain-tests.exe` 통과. 두 형식의 공개 편집 포트, 무변경·리비전 거절, 재열기와 Undo/Redo 바이트 일치.
- `wrapper-tests.exe`의 `parity_background_round_trip`, `gradient_preserves_first_page`, `rendered_border_obeys_scope` 각각 통과.
- 래퍼와 앱의 `cargo metadata --offline --locked --no-deps --format-version 1` 통과.

```powershell
cargo test --offline -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml first_page_png_digest
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --test native_page_background_png
```

로그는 worktree의 `build/rhwp-wrap/g055/`에 있다. 전체 Cargo 회귀, Win32 파일 선택 및 Direct2D, 독립 한글 열기·인쇄는 미실행이다.
