# NR-10 문단 나누기와 합치기 래퍼 검증

2026-11-23 · Windows x64 GNU · Rust/Cargo 1.93.1 · 개발 빌드

```powershell
pwsh -NoProfile -File scripts/Build-RhwpWrap.ps1 -Action Test -Offline
```

래퍼 테스트 10개가 통과했다. 추가 검증 3개에서 한글·이모지 범위의 캐럿 반환, 문단 시작·끝·빈 문단 경계, HWP와 HWPX를 나누고 합친 뒤 각각 다시 열기를 확인했다. 잘못된 UTF-8 범위, 합칠 다음 문단이 없는 경우, 구조가 있는 표 경계에서는 두 형식의 인코딩된 바이트가 유지됐다.

로컬 로그 `build/rhwp-wrap/test-paragraphs.log`의 SHA-256은 `91dabab2d7bb59afa2364e5887d85348d473732e895c5da8c8c57b35e4c49235`다. 범위는 같은 구역 안의 지원되는 본문 문단이다. 다음 작업은 Jueony 편집 명령과 Windows 입력으로의 연결이다. [래퍼 공개 계약](../../../engine/rhwp-wrap/.dosa/lib.md) · [회귀 테스트](../../../engine/rhwp-wrap/tests/paragraphs.rs)
