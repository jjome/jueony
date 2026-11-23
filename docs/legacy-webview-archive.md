# 레거시 WebView 편집기 보존

`codex/legacy-webview`의 `3c35a1e8`은 이전 WebView/Tauri 편집기, Node 실행기, rhwp 검수 빌드 입력과 검증 자료의 스냅샷이다. `9221fbe4`에는 네이티브 계획을 시작하기 전의 체크리스트도 있다. `main`에는 네이티브 설계·기능표, 고정 엔진 패치, 재사용할 저장 코드와 기능표가 직접 인용하는 자료를 가져왔다.

기존 기능표와 이음오피스 연결 기록의 경로는 해당 시점의 저장소 기준이다. `main`에서 빠진 파일은 스냅샷에서 확인할 수 있다.

```text
git log -1 codex/legacy-webview
git show 3c35a1e8:Start-Jueony.cmd
git show 3c35a1e8:apps/launcher/server.mjs
git show 3c35a1e8:apps/editor/src/adapters/http/local-model-gateway.ts
```
