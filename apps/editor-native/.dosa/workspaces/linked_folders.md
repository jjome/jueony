# 읽기 전용 Windows 연결 폴더

## 자기 계약과 사용 계약

사용자가 지정한 Windows 드라이브의 절대 디렉터리를 업무에 연결한다. 저장에는 정규 경로와 업무별 식별자를 사용한다. 두 업무에 같은 폴더를 각각 연결할 수 있으며, 같은 업무 안에서는 정규 경로가 중복되면 거부한다. 해제는 업무 상태의 연결 정보만 다룬다. 원본 데이터의 파일 열기, 이동, 복사, 이름 변경이나 삭제를 수행하는 API는 이 모듈의 범위 밖이다. [연결 코드](../../src/workspaces/linked_folders.rs)

`FolderRelativePath`는 연결 루트 내부의 상대 위치만 받는다. 상위 이동, 드라이브와 장치 이름, 대체 데이터 스트림, 빈 경로 조각을 거부한다. 폴더 목록은 현재 불러온 업무 상태와 정규 루트 아래의 한 단계만 조회한다. 각 단계의 Windows 핸들을 읽기 권한으로 열고 재분석 지점을 검사한다. 경로를 확인하거나 열거하는 동안 검사한 디렉터리 핸들이 일반적인 이름 변경과 교체를 차단한다. 재분석 지점이나 지원하지 않는 이름은 표시 목록에서 제외하며 생략한 수를 반환한다. 조회당 검사 대상은 4,096개로 제한한다. [Windows 재분석 지점](https://learn.microsoft.com/en-us/windows/win32/fileio/reparse-points-and-file-operations) · [Windows 파일 공유](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew)

연결은 저장한 경로의 현재 디렉터리를 연다. 원본이 이동되거나 사라지면 조회 오류를 돌려주고, 연결 해제는 폴더 존재 여부와 관계없이 시도할 수 있다. [업무 파일 저장소](store.md)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 연결 경로가 Windows의 일반 디렉터리인지 확인한다 | 드라이브와 경로 조각을 확인하고 정규 경로를 저장한다. 각 조각은 재분석 지점 자체를 여는 옵션으로 검사한다. | `CheckedDirectory::open`, `canonical_path`, `open_directory` |
| 외부 위치로 나가는 상대 경로를 거부한다 | 경로 조각에 이동, 특수 이름, 스트림 관련 문자가 없는지 먼저 확인한다. | `FolderRelativePath::parse`, `safe_component` |
| 현재 폴더의 다음 단계만 표시한다 | 보유한 경로 핸들 아래의 항목 이름과 종류를 확인한다. 파일 내용은 읽지 않는다. | `LinkedFolder::list` |
