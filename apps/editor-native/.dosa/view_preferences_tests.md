# 보기 배율 저장소 검사

[검사 코드](../src/view_preferences_tests.rs) · [저장 계약](view_preferences.md)

합성 임시 폴더에서 조회가 파일을 만들지 않는지 확인한다. 세 보기 모드, 15%와 300% 경계, 정수 배율과 저장 세대의 재열기, 동일 설정 반복 저장을 검사한다. 손상된 JSON, 최신 스키마, 잘못된 배율, 크기 제한, Windows 쓰기 잠금과 원자 교체 실패에서는 기존 파일 바이트를 비교한다. 독립된 프로세스가 적용 배율을 바꿨다가 원래대로 되돌려도 이전 세대로 저장할 수 없음을 확인한다. `workspace-reparse-tests`를 사용한 선택적 검사는 임시 프로필, 설정 파일, 잠금 파일에 각각 실제 Windows 연결 지점을 배치하고 외부 마커와 원본이 보존되는지 확인한다.

실제 Windows 창에서 보기 메뉴 명령으로 173%를 저장하고, 임시 사용자 프로필에서 다시 읽어 HWPX 열기와 새 문서에 적용했다. 저장이 편집 버전을 만들지 않고 HWPX 원본을 바꾸지 않는지 확인했다. `build/rhwp-wrap/test-editor-view-preference-window.log` SHA-256은 `a8a23fdf391e40206eb3f422ea7dffc83bd89fb52e97f920909d38db407816c7`다. Windows 저장소 테스트 4개와 독립 자식 실행을 기록한 `build/rhwp-wrap/view-preferences-probe/app.log` SHA-256은 `342b874829fc1d9c6476b67d4b3e88a8613b98934a8f3c8d2f1613bdb07c659c`다. 선택적 실제 연결점 테스트의 `reparse-authorized.log` SHA-256은 `56c4722f2b38f40f8de7876e074f2a32d50c70e41c6a4c3fbd12f8149dcef88c`다.
