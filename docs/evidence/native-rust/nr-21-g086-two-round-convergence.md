# NR-21 G086 두 회차 수렴

기준 `f3117723f4c617c7d1a0ee07ea64d277ebf84dc4`. 일반 1702의 반복 모드에서 첫 두 완료 응답이 고정한 본문 슬롯의 동일한 비어 있지 않은 교체 문자열을 반환하면 세 번째 요청을 만들지 않는다. 원래 탭·편집기·리비전·선택을 대조한 뒤 기존 본문 변경 비교와 최종 편집 승인을 사용한다. 후보 번호 선택은 필요 없다. 최종 승인 이후 기존 사본 검사와 한 번 Undo를 유지한다. 빈 문자열, 변경 없는 후보와 잘못된 입력은 기존 검토 경계에서 거절한다.

단일 응답의 배열에서 중복된 항목은 계속 거절한다. 첫 두 문자열이 다르면 기존 최대 세 회차가 적용되며, 세 번째가 앞선 후보를 단순 반복하는 경우에도 중복 오류를 유지한다. 저장 형식과 기록 동의는 변경하지 않았다. 기록 승인 적합성은 별도 커밋 `8a9e36d0`에 보존했다.

정식 255패치 엔진 `14adbbf83c779371` 캐시, Rust 1.93.1 Windows GNU, 폐기용 문서·프로필과 localhost WinHTTP를 사용한다. 로그와 링크 스크립트 경로는 `build/rhwp-wrap/n045-app/g086-convergence`다.

```powershell
& $testBinary --ignored native_agent_candidate_menu_bounded_calls --nocapture --test-threads=1
& $testBinary --ignored native_agent_candidate_menu_winhttp_roundtrip --nocapture --test-threads=1
cargo check --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native
```

일반 Cargo 검사와 두 Win32 표적이 통과했다. 양형식에서 반복 28개 및 단일 배열 14개 사례를 확인했다. 각 형식의 수렴 승인·거절 시험에서 최대 3회로 전송을 승인했으나 두 요청만 도착했다. 한 번의 최종 편집 확인만 보였고 승인 전 본문은 유지됐다. 승인 시 새 사본 재열기와 한 번 Undo를, 거절 시 무변경·추가 Undo 없음을 확인했다. 양형식 단일 배열의 중복은 계속 거절됐다.
