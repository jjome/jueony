# NR-11 N012 글자 스타일 정의 변경의 참조 경계

기준 `641d12043`. 기존 일반 본문 메뉴는 저장된 글자 스타일의 정확한 CharShape ID를 선택된 범위에 적용한다. 네이티브 가져오기와 저장 회귀는 정의·이웃·범위·Undo를 대조한다. 현 래퍼의 본문 쓰기는 문자별 CharShape를 저장하며 글자 스타일 선언 ID를 새로 저장하는 포트가 없다. 따라서 같은 CharShape ID를 공유하는 직접 서식과 이전 스타일 적용의 출처를 알아내 자동 갱신하는 동작은 지원하지 않는다.

독립 래퍼 표적은 합성 HWP/HWPX에서 글자 스타일을 가져온 후 A에는 공개 스타일 명령으로, 인접 B에는 직접 ID를 지정해 같은 저장 CharShape를 만든다. 시험용 사본의 선언만 새 CharShape ID로 바꿔 저장하고 다시 열어 두 글자의 기존 참조가 유지되는지 확인한다. A에 새 정의를 명시적으로 재적용하면 A만 바뀌고 한 번의 체크포인트 복원으로 원래 바이트와 두 참조로 돌아와야 한다. 공개 정의 편집 기능과 기존 보호 경계는 건드리지 않았다.

```powershell
cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::character_style::n012_repointed_character_definition_preserves_existing_shape_references -- --exact --test-threads=1
```

공유 슬롯 조율에 따라 이번 작업에서 Cargo, 링크 및 Win32 실행은 하지 않았다.
