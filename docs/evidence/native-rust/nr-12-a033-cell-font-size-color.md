# NR-12 A033 단순 셀 글자 크기와 글자색

기준은 `5200e805d6fae0d2862f262a2b234fff194d5183`이다. AI 메뉴 1815의 같은 단일 셀 흐름에서 굵기, 1–200pt 정수 크기, `#RRGGBB` 글자색 중 하나를 로컬에 고정한다. 기존 굵기 도구·로컬 1814는 유지한다. 크기와 색은 공통 고정 지시와 슬롯 0만 전송하며, 실제 속성 값·주소·원문은 로컬 검토에 남는다. 별도 적용 확인에서 탭·셀·버전·원본 신원·잠금을 다시 확인한다.

기존 굵기 래퍼의 한 쪽 비병합 표, 단일 문단·단일 CharShape, 필드·보호 검사를 공유한다. A029와 같은 `fontSize`·`textColor` 엔진 속성을 써서 각 요청에 한 개 CharShape 속성만 허용한다. 원자 편집의 섹션·자원 비교와 같은 형식 사본 재열기 전에 페이지 셀 표시 영역·치수도 대조한다. 배경색·세로 정렬은 별도 범위다.

## 래퍼 검증

Windows GNU Rust 1.93.1과 256패치 준비 엔진 `b6aa318a7e40efc6`를 재사용했다. 매니페스트 SHA256은 `ca6654888fff9d65314e87eddf42142c606d0b4a19554b7027b9d87d5822833a`다. 새 출력을 작업트리의 무시 디렉터리 `build/rhwp-wrap/a033-cell-bold`에 저장했다. 각 표적은 `--nocapture --test-threads=1`로 실행했다.

| 실행 | 결과 | 원시 로그 SHA256 |
| --- | --- | --- |
| `font-wrapper.exe a033_single_cell_bold_round_trip` | 1 통과. 양형식 굵기 회귀와 기본 높이에서 행을 밀어내는 11pt 변경의 원자 거절·바이트 보존 | `6d33b0397d477d82d5ea295b615c00bb4967259c4c41d68ca9fc45860d5f8839` |
| `font-wrapper.exe a033_cell_font_size_and_color_keep_rendered_grid` | 1 통과. 양형식 9pt·RGB 재열기와 표시 셀 위치·폭/높이·이웃 보존, 범위 밖 값 거절·체크포인트 복원 | `2d95f3aedef9a33c72eaef6bf87cb93ee776035caaf856b259a1a8467c1789f1` |
| `font-wrapper.exe a033_cell_font_rejects_named_cell_and_preserves_neighbor_field` | 1 통과. 양형식 이름이 있는 대상 셀 거절·바이트 보존, 일반 셀 적용 뒤 이웃 필드와 원문 재열기 | `dc2c32b92bd784dcd1285d153e43b8c181f07bf801b95e649ab06538a0d7b9ab` |

## 격리 Win32 검증

현재 소스의 Windows 래퍼·에디터 RLIB와 Win32 시험 바이너리를 오프라인으로 다시 빌드했다. 시험 빌드의 컴파일 기능은 `native-isolated-desktop-tests`와 `model-loopback-tests`다. 빌드 종료 0, 원시 로그 SHA256 `aeb622f87e23f3eb6c29c6153e47ec054e945ddd47d5669936de7012b9e8752e`. 각 표적은 격리 프로필에서 `--nocapture --test-threads=1`로 실행했다.

| 실행 | 결과 | 원시 로그 SHA256 |
| --- | --- | --- |
| `window.exe native_openai_a033_cell_bold_release_menu` | 1 통과. 실제 1815 HWND와 로컬 loopback. 양형식에서 굵기·크기·색 적용, 새 사본 재열기, 한 번 Undo, 다른 속성·이웃·치수·여백·원본 보존. 양형식 크기·색 취소, 크기·색 모델 인자 주입과 범위 밖 크기·잘못된 색, 오래된 셀·탭 거절 | `a32dc66d89913ad6ed6119de37cd04a735ac2af5e8e93d8ef9fd25f789a93023` |
| `window.exe native_a033_local_cell_bold_menu_round_trip` | 1 통과. 1814 굵기 회귀 | `39d1b858dd75b538eb51e9af0dfeb7b708a651e2f310a132e1d043991b36f14c` |
| `window.exe native_openai_a033_cell_alignment_release_menu` | 1 통과. 1816 왼쪽·가운데·오른쪽 회귀 | `6513f99fc5f2a8b73ff3e802b2904c52a5419d98d392d855393593f6538c456e` |
| `window.exe win32_menu_ids_match_only_genuine_menu_commands` | 1 통과. 기존 ID 매핑 및 고유성 | `707e95b107278edbf5373ee696c888e966ca3fb1a83091935098d4e4bb00387e` |

실제 외부 공급자, 독립 한글 앱, 정규 설치 패키지, 배경색 및 세로 정렬은 미실행이다.
