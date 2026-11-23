# NR-15 / B079 캡션 Editing·Host 명령

[글상자와 동일한 공개 명령](nr-15-host-textbox.md)에 `BodyObjectStory::Caption`을 전달한다. 소유자 검색은 기존 캡션이 있는 본문 직속 표·그림을 반환한다. 주소와 내부 문단 번호는 조회에 사용한 문서 버전에 묶인다. 수정 요청은 그 버전, 소유자, 문단 번호와 UTF-8 바이트 범위를 전달한다. 창에서는 변경 후 반환된 버전으로 다시 조회한다. 평문만 교체할 수 있고 다른 편집 범위는 [wrapper 호출 계약](nr-15-body-caption-edit.md)에 정리했다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --test native_object_stories
git diff --check
```

Host 검증의 표 캡션은 HWP와 HWPX에서 잘못된 소유자·UTF-8 범위·오래된 버전을 거부하는지 확인한다. 오류 후 원본 출력과 빈 이력, 정상 명령 후 한 단계의 버전 변화, Undo·Redo 각 한 번으로 전후 저장 바이트 복원, 같은 형식 재열기 후 소유자와 텍스트를 비교한다. 그림 캡션의 양형식 편집과 쓰기 직후 강제 롤백은 wrapper 테스트에서 검증했다.

검증된 Windows GNU 캐시에 새 wrapper·editor 라이브러리를 링크한 `rustc --test apps/editor-native/tests/native_object_stories.rs` 실행 결과는 글상자·캡션 2건 통과, 실패 0건이었다.
