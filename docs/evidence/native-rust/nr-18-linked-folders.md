# NR-18 Windows 업무별 연결 폴더 검증

2026-11-23 · Windows x64 GNU

업무별 로컬 폴더를 읽기 전용으로 연결하고, 한 단계씩 목록을 표시하며 업무 경계 안에서만 탐색한다. 기존 스키마를 읽을 때 없는 연결 목록을 복원할 수 있다. 기본 Windows 검사 8개에서 두 루트·업무 분리, 중복과 범위 이탈 거절, 이름 변경 중 경합, 연결 해제 뒤 원본 바이트 보존을 확인했다. 별도 Windows 검증에서는 실제 정션이 연결 대상이나 하위 폴더를 바꾸지 못하고 원본이 유지되는 것을 확인했다. 심볼릭 링크는 해당 Windows 프로세스의 생성 권한이 없어 실물 검사 범위에 포함되지 않았다. [연결 폴더 계약](../../../apps/editor-native/.dosa/workspaces/linked_folders.md) · [검증](../../../apps/editor-native/.dosa/workspaces/linked_folder_tests.md)

`build/rhwp-wrap/test-editor-linked-folders.log` SHA-256은 `ef67ae3c8f423da205be046abc3f0f4db79518aa538d6e98bd1827efaa1aa076`이고 `test-editor-linked-folders-reparse.log` SHA-256은 `cfab0544750b90346168b591adc180ac6e514cfbe212e768b040fb0d40af90f8`다. 편집기 연결·목록 화면은 후속 작업이다.

실제 Windows Shell 폴더 선택기에서 소유 창을 확인한 뒤 취소와 한글·이모지 이름의 임시 폴더 선택을 검증했다. 원본 바이트와 현재 실행 폴더를 유지했다. 별도 Windows 잠금 빌드 6개가 통과했으며 `build/rhwp-wrap/test-editor-folder-picker.log` SHA-256은 `7bf995c9c80ea2efe58448d8505c417b2cc6eb4a1df03a8109cb1e1a883cf08e`다. [Windows 폴더 선택](../../../apps/editor-native/.dosa/folder_picker.md)

업무 관리 창에서 현재 업무의 연결 폴더를 추가하고 기준 폴더와 하위 폴더를 오가며 탐색한다. 해제는 선택한 한 항목만 확인하고 기본 선택은 취소다. Windows 격리 검사 10개와 실제 편집기 바이너리의 업무 대화상자 검사 4개에서 Shell 선택, 연결·중복 처리, 현재 업무 분리, 없는 폴더 표시·해제와 원본 바이트 보존을 확인했다. `build/rhwp-wrap/test-editor-folder-browser.log` SHA-256은 `c9f8f9c43228bb5c76c2e5881ca9c20e6969a3d9393519b5bb7cd8df4facbb2f`이며 `test-editor-folder-browser-app.log` SHA-256은 `d19307574f3a6b0c9c9f7542b435f9d8fa9292d0fbf9620f1ef5e793ab34357b`다. [업무 관리 창](../../../apps/editor-native/.dosa/workspace_dialog.md)
