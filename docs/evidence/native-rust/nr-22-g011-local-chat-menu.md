# NR-22 G011 · 로컬 채팅 메뉴와 승인

제품 기준 `6b3b02c64e3855e910b13fa4d8c6b8da7b97c22f`에 [포트 입력 후보](nr-22-g011-local-model-dialog.md)를 먼저 적용했다. AI 메뉴의 `OpenAI 호환 로컬 요청…`은 빈 포트와 모델 입력을 열고 현재 업무·채팅에서만 동작한다. 새 메뉴 명령은 기준에서 미사용을 확인한 `1819`다.

질문 검토 창은 모델과 전체 로컬 주소를 표시한다. 자료를 선택한 경우 기존 자료 미리보기에서 정확한 발췌와 주소를 별도로 승인한다. 이후 원문 검증을 통과한 발췌만 넘기며, 탭/문서 버전과 현재 업무·채팅의 저장소 리비전을 발송 직전에 다시 확인한다. 매 요청마다 새 설정 및 승인으로 작업자를 시작하고 기존 공식 모델 설정을 덮어쓰지 않는다. 자격증명 저장소나 Agent 편집 도구는 경유하지 않는다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- native_local_model_menu_sends_only_after_review_and_leaves_document_intact --ignored --test-threads=1
```

새 메뉴 표적은 폐기 프로필에서 실제 HWND 승인과 루프백을 실행하며, 발췌가 없는 요청에서 승인 취소 시 연결 없음, 승인 뒤 텍스트 결과, 열린 문서 버전과 기존 공식 모델 설정 보존을 검사한다. 발췌 전송과 리디렉션 차단은 [기존 어댑터 표적](nr-22-g011-openai-compatible-loopback.md), 연결 뒤 취소는 [기존 작업자 표적](nr-22-g011-local-chat-worker.md) 범위다.

Windows 제품 테스트 바이너리의 메뉴·작업자 취소·공식 모델 설정 표적 3건과 기존 XLSX 자료 미리보기·송신/오래된 자료 차단 회귀 1건을 실행해 모두 통과했다. 로컬 메뉴에서 발췌를 선택하고 그 발췌를 같은 요청으로 송신하는 전체 흐름과 승인 중 탭 변경은 별도 재현 범위로 남았다.

- `build/nr22-g011-local-settings/menu-run.log` SHA-256 `c684e1afb69a607c6c73b6f6ac6e685d90fdc6116dd17eb65eab11210e30e50e`
- `build/nr22-g011-local-settings/reference-regression.log` SHA-256 `a932800b6fe6b49f6010116ddf4ce9adcd66be9c504fee2af6a5e969584c8c83`
