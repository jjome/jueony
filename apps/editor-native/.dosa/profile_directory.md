# Windows 프로필 내 앱 데이터 경로

이 문서는 [Windows 프로필 위치](../src/profile_directory.rs)에 대응한다. Windows Shell에서 현재 사용자 LocalAppData를 구하고 제품 아래 기능별 경로만 사용한다.

## 자기 계약과 사용 계약

| 데이터 | 경로 | 생성 시점 |
| --- | --- | --- |
| 자동 복구 | `Jueony/NativeRecovery` | 첫 복구본 게시 |
| 모델 키 | `Jueony/ModelCredentials` | 사용자가 암호화 보관 승인 |
| 업무·채팅 | `Jueony/Workspaces` | 처음 업무 관리 열기 |

`legacy_connections_file`은 이전 실행기가 쓰던 `Jueony/connections.dpapi`의 경로만 계산한다. 파일이나 폴더를 만들지 않으며 읽기는 [이전 실행기 키 가져오기](model_runtime/legacy_connections.md)가 맡는다.

## 로컬 IPR

1. Windows 알려진 폴더의 경로를 확인하고 반환 메모리를 해제한다.
2. 조회는 폴더가 없으면 빈 결과를 반환한다. 생성은 정해진 하위 폴더만 만든다.
3. 경로의 폴더가 파일 또는 재분석 지점이면 사용을 중단한다.
