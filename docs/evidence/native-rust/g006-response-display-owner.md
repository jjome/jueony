# G006 승인 채팅과 지연 응답 표시

기준 `5555b857`. 응답 표시 직전에 승인 당시의 업무 및 채팅 ID를 현재 업무 스냅샷과 대조한다. 일치하면 기존 응답 및 저장 확인을 열고 저장 시 기존 리비전 검사도 수행한다. 다른 업무·채팅이 선택돼 있거나 현재 소유를 확인할 수 없으면 응답 본문과 저장 확인을 표시하지 않는다. 변경은 채팅 기록이 연결된 텍스트 응답 경로에 한정한다. N004 문서 편집 승인과 외부 요청 전송은 기존 경로를 따른다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native native_response_history_requires_separate_save_confirmation
git diff --check
```

격리 Win32 가짜 모델의 승인 및 일반 응답에서 저장 승인과 저장 취소를 확인한다. 진행 중 같은 업무의 다른 채팅과 별도의 업무로 각각 전환한 뒤 응답을 도착시키고 두 모달 억제, 포커스, 문서 버전, 기록 및 스냅샷 바이트를 대조한다. 외부 호출, 실제 키, 표시 직후 다른 프로세스에서 발생하는 추가 전환과 디스크 I/O 장애는 범위 밖이다.

최종 표적 검사 1개 통과. 제품 변경은 응답 표시 직전 소유 확인 및 안내로 한정했다.
