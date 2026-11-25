# NR-21 A025 머리말 변경 승인 후 원본 교체

고정 기준은 `3386c04f2b53c4d1d1dd79ece76ebda3b98d58df`다. 기존 A025 증거는 전송·편집 취소, 잘못된 응답, 응답 처리 전 탭·리비전 변경과 양형식 저장·재열기 및 한 Undo를 포함한다. 이번 검사는 승인된 Win32 적용 메시지가 대기하는 사이, 활성 탭·리비전·머리말을 그대로 둔 채 원본 경로의 파일만 동일 바이트의 별도 파일로 교체한다.

제품 코드를 유지한 기준 하니스에서 A025 메뉴 1658과 합성 OpenAI 슬롯 0 응답으로 실제 편집 승인까지 진행했다. 기존 파일 바인딩이 교체를 감지했지만 적용 메시지를 처리하자 HWP의 리비전이 0에서 1로 증가했다. 기준 실행은 첫 실패에서 중단했다.

A025의 기존 적용 포트에서 탭·스토리 서명을 확인한 뒤, 공통 Agent 원본 확인을 실제 편집 직전에 호출한다. 이 포트는 Windows 파일 ID와 바이트 지문이 묶인 기존 파일 바인딩을 사용한다. 파일 바인딩이 없는 문서의 기존 처리도 재사용한다. 창과 메뉴, 공급자 전송, 다른 Agent 도구는 변경하지 않았다.

## 재현 명령

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features model-loopback-tests,native-isolated-desktop-tests native_openai_a025_rejects_same_bytes_source_replacement_after_approval -- --ignored --nocapture --test-threads=1
```

로컬에서는 공식 엔진 `2d33cc40da36477e` 256패치의 작업 04 캐시와 호환 Windows 바인딩으로 표적 하니스를 링크했다. `build/rhwp-wrap/n045-app/a025-source`의 `run.ps1`으로 폐기 프로필, 비활성 Win32 데스크톱 및 합성 localhost WinHTTP만 사용했다. 기준은 `baseline.log` 및 `baseline.stderr.log`, 수정 표적은 `final.log` 및 `final.stderr.log`를 참조한다. 기존 통과 사례와 전체 제품 검사는 재실행 범위에서 제외했다.

수정 후 Win32 표적 1건이 통과했다. HWP와 HWPX 모두 교체 뒤 적용을 거절했고 머리말과 꼬리말의 내용, 문서 리비전, 두 파일의 동일 바이트, 빈 적용 큐와 Undo 기록 부재를 확인했다.
