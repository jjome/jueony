# NR-11 N011 네이티브 스타일 사본의 교차 형식 리소스

기준 `9bcc3ab4c`. 52차 `batch52-test-types/approved-hwnd/native_style_export_save_dialog_and_import_roundtrip.stderr.log` SHA-256 `5fa4b488ee82b78465cccac4ae28f4cda4da4cfa8edf6c698326ad4e7c4c7a2d`. 로그의 revision 0 대 1은 가져오기 실패 지점이며, 앞선 HWPX 내보내기·재열기·선언 확인은 이미 통과했다. 실패 방향은 내보낸 HWPX 문단 스타일을 기존 HWP 대상에 가져오는 경우다.

기존 제품 오류 메시지는 리소스 대조, 다음 스타일 참조, 대상 DocInfo 재생성 등 실패가 같은 안내로 합쳐진다. 로그에 개별 레코드 또는 ID가 없어 어느 리소스가 최초로 다르게 비교되는지 확정하지 않았다. 특히 동일 위치의 BorderFill 비교, 일곱 FACE_NAME 슬롯, TabDef·ParaShape·CharShape, 다음 스타일을 구분해야 한다. 0번 스타일의 기존 교차 형식 회귀는 실패 시료의 실제 본문 스타일과 HWPX 내보내기 왕복을 거치지 않는다.

작은 래퍼 표적은 제품과 같은 A4 시료로 HWP 대상과 빈 HWPX 스타일 사본을 만든다. 개별 리소스 판정과 다음 스타일 매핑·DocInfo 재생성 결과를 출력한 다음 실제 공개 가져오기를 실행한다. 실패 시 대상 직렬화 보존을 요구하며, 성공하면 HWP 재열기에서 대상 텍스트와 새 선언을 확인한다. 소스와 로그만 검토했으며 제품 매핑이나 보존 규칙은 수정하지 않았다.

```powershell
cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::paragraph_alignment::tests::n011_probe_hwpx_style_copy_into_hwp_body_style -- --exact --nocapture --test-threads=1
```
