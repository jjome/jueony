# NR-17 G105 31차 공식 257 Shell 재검증

31차 격리 실행 파일의 소스는 0a2421af8이다. 공유 EXE를 읽기 전용으로 실행했고 전후 SHA256 F27F54EC1568F746F84AB60FFF6AEA0425C9185FFE2DC3B3DC186816BF7D9C63이 일치했다. 전용 build/g105-batch31-shell/run-hwnd.ps1에서 TEMP, TMP, APPDATA, LOCALAPPDATA를 새 폐기 폴더에 지정했다. 내장 합성 입력만 사용했으며 새 링크는 없었다.

정확 필터 window::window_tabs_test::g105_captioned_overlap_shell_save_keeps_origins_and_one_undo에 --exact --include-ignored --test-threads=1 --nocapture를 사용했다. 바깥 하니스 및 격리 자식 각각 1개 통과, 종료 0. 두 부호에서 Shell 취소·승인, 사본 재열기, 한 Undo와 일반 저장, 원본 보존을 확인했다. 캐럿 행 시작은 양쪽 모두 [0, 54, 107, 161, 214, 267, 321]이었다.

- plus.hwp 저장 SHA256 4cbbf05b59f363fdd39671c1bdbc6ffb3dd78bd435abebdc32406c5f52e5109e
- minus.hwp 저장 SHA256 fdd33ba0d1ac730cc14bf538533ea15b102efa58dff9b54371818d3d69371835
- stdout.log SHA256 8945EA2BABC71EE2EF71D75BA17B37A646CAE5BFFE1626D9A7DBD6FDCB3C523B. 원시 출력, 명령, 종료 상태는 build/g105-batch31-shell/approved-hwnd에 있다.

Redo는 기존 테스트를 확장할 수 있다. Undo 뒤 사본 검수에서 대상 경로를 복제해 유지하고, 현재 탭에 Redo를 한 번 보낸 뒤 일반 저장한다. 별도 편집기로 다시 열어 편집된 선행 문단, 기존 geometry의 캐럿·표·캡션 소유, 최초 승인 저장 SHA256, 원본 파일 ID·바이트를 대조하면 된다. 두 번째 Undo의 이력 없음 확인을 유지한 채 뒤에 붙일 수 있다. 이번 회차는 32차 제품 및 시험 소스를 변경하거나 Redo를 실행하지 않았다.
