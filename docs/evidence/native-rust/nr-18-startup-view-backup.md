# NR-18 G034 · 시작 보기 백업

Windows의 `ViewPreferencesStore::export_startup_view`는 UTF-8 JSON 바이트를 반환한다. 설정 파일이 없으면 현재 기본값인 쪽 맞춤을 내보낸다.

```json
{"format":"jueony-startup-view","version":1,"view":{"mode":"percent","percent":175}}
```

`import_startup_view`는 승인 전에 읽은 대상 리비전과 백업 바이트를 받는다. 512바이트 제한, 형식과 버전, 배율을 검증한 뒤 기존 저장 잠금과 원자적 게시를 사용한다. 오래된 리비전에는 `Conflict`, 손상된 백업이나 대상에는 `CorruptSnapshot`, 미래 버전에는 `UnsupportedSchema`를 반환한다. 파일 선택과 백업 파일 쓰기는 호출자가 담당한다.

지원 범위는 시작 보기의 쪽 맞춤, 실제 크기 및 숫자 배율이다. 업무·채팅, 문서별 보기, 다른 환경 설정과 구형 WebView 업무 내보내기는 별도 데이터다.

Windows 검사 명령은 `cargo test --offline --locked --lib view_preferences::tests`다. 합성 업무와 문서별 배율을 가진 대상에 백업을 재가져오고 소스·업무·문서별 설정 바이트를 비교한다.
