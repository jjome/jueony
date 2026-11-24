# G018 표·쪽·문서 보기 명령의 실패 판정

기준 `fbd33d5a3342c93faef14d45bd8d5cd6a8c4b73c`. 기존 Win32 명령과 검토 경로를 고정 기준에서 실행한다.

| 범위 | 검증 대상 |
| --- | --- |
| 표 날짜 채우기 | 잘못된 날짜·범위와 검토 중 탭/문서 변경이 적용되지 않으며, 파일 재열기 시 검증한 셀과 원본을 유지한다. |
| 구역 용지 범위 | 역순·문서 밖 범위와 취소의 개별 안내를 확인하고 Undo가 새 변경을 되돌리지 않는지 확인한다. 정상 범위는 저장·재열기까지 비교한다. |
| 시작 보기 백업 | 취소·점유 출력·손상 입력이 기존 설정과 대상 바이트를 보존한다. 두 형식의 열린 문서에서 정상 가져오기는 현재 배율·문서 버전·본문과 원본을 유지한다. |

```powershell
$cases = @(
  'native_date_fill_rejections_preserve_files_and_table_history_in_both_formats',
  'selected_section_range_menu_validates_cancels_and_saves_both_formats',
  'native_startup_view_backup_menu_preserves_cancelled_existing_and_damaged_files',
  'native_startup_view_rejects_source_replacement_during_approval'
)
foreach ($case in $cases) {
  cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native $case
}
git diff --check
```

보기 검사의 오류 입력은 손상 백업과 이미 존재하는 출력이다. 모든 모호한 리소스 유형이나 두 형식 간 변환 실패를 직접 재현하는 검사는 별도다.

최종 오프라인 Win32 표적 4개가 통과했다. 추가 보기 검사는 승인 중 합성 백업이 다른 내용 또는 미래 버전으로 교체되면 거절하는 HWP 사례다. 제품 변경은 없었다.
