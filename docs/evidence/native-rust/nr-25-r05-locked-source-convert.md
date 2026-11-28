# R05 휴대용 Windows 키트의 잠긴 원본 사본 변환

`d9dd496e446906c63d518c79de13184d6e771ee6`과 정규 엔진 259 `41f7050456583572`의 ZIP에서 `jueony-doc`을 추출했다. 패키지 매니페스트와 배포 파일을 대조하고, `--help`에 등록된 `convert <원본> <사본>`과 `inspect <사본> 1`을 폐기 경로에서 실행했다. 도움말을 포함해 제품 CLI 7회 모두 기대한 종료 코드와 일치했다. [배포 ZIP 검증](nr-25-d9dd496e4-windows-kit.md)

| 합성 변환 | 원본 잠금 중 | 같은 명령의 잠금 해제 후 재시도 |
| --- | --- | --- |
| HWP → HWPX | 별도 Windows 읽기에서 공유 위반 `32`. 변환은 종료 `1`, 빈 표준 출력, `ReadFailed`였다. 출력 디렉터리의 파일 사건과 엔트리는 0이었다. | 종료 `0`. 임시 파일 생성과 `converted.hwpx`로의 이름 변경이 관찰됐다. `inspect`로 1쪽을 다시 열었다. |
| HWPX → HWP | 별도 Windows 읽기에서 공유 위반 `32`. 변환은 종료 `1`, 빈 표준 출력, `ReadFailed`였다. 출력 디렉터리의 파일 사건과 엔트리는 0이었다. | 종료 `0`. 임시 파일 생성과 `converted.hwp`로의 이름 변경이 관찰됐다. `inspect`로 1쪽을 다시 열었다. |

소유 핸들은 각 합성 원본을 `FileShare.None`으로 열고 프로세스 종료까지 유지했다. 해제 뒤 같은 원본과 대상을 재사용했다. 원본 두 개, 최종 출력, 추출 패키지 및 원본 ZIP의 지문을 전후 대조했다.

| 파일 | SHA-256 |
| --- | --- |
| ZIP | `bd81154a11c5cc046b1b4c672fd3517a8dd4d24bd6d2ff1960691bdf48560bef` |
| `jueony-doc` | `21c0803592089dc990a421e0163071f2795662c619db5fe293649499c5a68626` |
| 결과 `build/nr25/r05-d9dd496e4-doc-lock/r05-results.json` | `b8ae0683a1bb48803955d2e1cb69081076aa726f236c21d01ec0ddb59b5bcfdf` |
| 격리 실행 `build/nr25/p259/verify-r05-doc-source-lock.ps1` | `e2bfbd80b023ef7409c649bb271d5f0fcdfef9526ee63f5b99441ee3c1c807a4` |

검증 범위는 배포 CLI의 원본 읽기와 새 사본의 게시다. GUI 일반 저장, 게시 직전과 다시 읽기 사이 경합, 복구·취소는 별도 검증 범위다.
