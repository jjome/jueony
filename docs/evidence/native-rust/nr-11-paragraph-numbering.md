# NR-11 A015 저장된 문단 번호 적용·해제

## 편집기 명령 계약

- `Jueony::paragraph_numbering(version, paragraph)`는 일반 본문의 번호 참조를 조회한다.
- `Jueony::set_paragraph_numbering(version, paragraph, Some(ParagraphNumbering { definition_id, level }))`는 같은 문서에 이미 저장된 번호 정의를 적용한다. 정의 ID는 1부터, 수준은 0부터 6까지다. `None`은 번호를 해제한다.
- 호출자는 대상 문단과 적용 전 `DocumentVersion`을 전달한다. 성공 시 반환 버전을 반영한다. 현재 값 재적용은 버전과 이력을 유지한다. 실제 변경은 Undo 한 건이다.
- 번호 정의 생성, 글머리표, 개요 번호 및 특수 영역은 이 명령 계약의 후속 범위다. 혼합 글자 서식과 명시적 번호 다시 시작은 고정 엔진의 적용 검증에서 거절될 수 있다.

변경은 엔진의 본문 번호 토큰 검증과 래퍼의 문단·공유 리소스 검증을 통과해야 한다. 래퍼는 번호 적용 뒤 검증에 실패하면 체크포인트를 복원한다. 공유 UI는 편집기 API를 호출하는 지점에서 연결할 수 있다.

## 검사 재현

```powershell
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --target-dir build/rhwp-wrap/numbering-target --lib paragraph_alignment
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/numbering-target --test native_paragraph_numbering
```

준비된 Windows GNU 도구와 고정 엔진 캐시를 사용해 현재 소스를 직접 컴파일했다. `build/rhwp-wrap/numbering-wrapper-tests.exe paragraph_alignment --nocapture`는 6건, `build/rhwp-wrap/numbering-editor-tests.exe --nocapture`는 1건 통과했다. 두 매니페스트의 `cargo metadata --offline --locked`도 통과했다.

래퍼 테스트는 엔진이 의미가 다른 문단 모양을 재사용하는 실패를 주입하고 두 형식의 바이트, 리소스, 레이아웃 복원을 확인했다. 편집기 테스트는 두 형식 재열기, 기존 정렬·간격·스타일·글자 상태, 오래된 버전 거절, 잘못된 번호 및 혼합 서식 거절 뒤 바이트 유지와 Undo/Redo를 확인했다.
