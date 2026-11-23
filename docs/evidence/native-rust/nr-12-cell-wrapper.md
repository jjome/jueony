# NR-12 기본 표 셀 읽기·편집 검증

2026-11-23 · Windows x64 GNU · Rust/Cargo 1.93.1 · 개발 빌드

```powershell
pwsh -NoProfile -File scripts/Build-RhwpWrap.ps1 -Action Test -Offline
```

래퍼 테스트 14개가 통과했다. 추가 검증 4개는 지원되는 표 셀의 한글·이모지 편집과 HWP/HWPX 재열기, 이웃 셀·표 너비·글자 서식 보존, 잘못된 UTF-8 범위·주소, 병합·보호 셀 거절을 확인했다. 실패하거나 변경이 없는 요청 후 두 형식의 인코딩 바이트가 유지됐다.

로컬 로그 `build/rhwp-wrap/test-cells.log`의 SHA-256은 `eafd47321dc5e928b888a75dd33548246c8c0a1e1f28474586ca9f1fff85537d`다. 적용 범위는 본문의 직속 단순 표다. 병합 셀 편집, 중첩 표, 화면 위치를 문서 셀 주소로 변환하는 기능은 다음 단계다. [셀 공개 테스트](../../../engine/rhwp-wrap/tests/cells.rs)

Jueony 공개 경로로 2×2 표를 삽입하고 한글·이모지 셀을 편집했다. 새 캐럿과 버전, 같은 내용 적용에서 버전 유지, 오래된 버전 거절, 인접 셀 보존, 두 형식 재열기와 셀 이력 복원을 확인했다. `build/native-main-migration/undo-probe/table-test.log`의 SHA-256은 `13dab21ef08ed53663a0697b1de06fffda9f4b416f89d119ed86ab15c2fd421f`다. [Jueony 표 검사](../../../apps/editor-native/tests/native_table_flow.rs)
