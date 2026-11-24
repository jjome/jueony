# NR-22 N036 — 로컬 CPU 임베딩·하이브리드 실측

기준 `639c8fa4fdbb691f2f6c654faf7f3e419c61d0c1`의 고정 입력, 기존 질문 순위와 BM25 로그를 사용했다. Codex 워크스페이스 번들 `26.1119.11507`의 Windows x64 CPython **3.12.14**에서 로컬 캐시의 NumPy 2.5.5, ONNX Runtime 1.23.2, tokenizers 0.22.1을 불러왔다. 모델과 토크나이저는 [사전 점검](nr-22-n036-embedding-preflight.md)의 SHA-256과 일치했다. 추론 결과 네 파일에서 각각 `CPUExecutionProvider`, 384차원과 질의 개수를 확인했다. 네 입력 파일의 SHA-256은 준비 실행의 고정값과 동일했다.

기존대로 E5 코사인 점수 0.80 이상, 최대 64개 발췌를 사용했다. 하이브리드는 그 발췌와 BM25가 공통으로 회수한 발췌에 reciprocal rank fusion(`k=60`)을 적용했다.

| 지표 | 기존 질문 순위 | BM25 단독 | E5 임베딩 | E5+BM25 |
| --- | ---: | ---: | ---: | ---: |
| 고정 코퍼스 정답 문서 Top 1 | 13/18 | 13/18 | 10/18 | 12/18 |
| 고정 코퍼스 기대 근거 모두 포함 | 13/18 | 11/18 | 13/18 | 11/18 |
| 고정 코퍼스 최신 판본 Top 1 | 3/4 | 1/4 | 2/4 | 2/4 |
| 고정 코퍼스 무답 오탐 | 0/4 | 3/4 | 3/4 | 3/4 |
| 별도 변형 정답 문서 Top 1 | 4/4 | 3/4 | 3/4 | 3/4 |
| 별도 변형 기대 근거 포함 | 4/4 | 4/4 | 4/4 | 4/4 |
| 별도 변형 최신 판본 Top 1 | 1/1 | 0/1 | 0/1 | 0/1 |
| 별도 변형 무답 오탐 | 0/2 | 2/2 | 2/2 | 2/2 |

| 범위 | 발췌 / 질의 | 모델 로딩 (ms) | E5 색인 (ms) | 질의 합계 (ms) | 융합 합계 (ms) | 최대 작업 집합 (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 민원 업무 | 140 / 19 | 1,583.3 | 1,792.7 | 182.7 | 0.498 | 466.7 |
| 민원 업무와 임시 회의록 | 159 / 2 | 1,490.7 | 2,304.8 | 21.1 | 0.058 | 466.9 |
| 재난 대응 업무 | 65 / 1 | 1,317.3 | 550.7 | 7.7 | 0.021 | 442.6 |
| 별도 시설 변형 | 8 / 6 | 1,466.1 | 50.9 | 43.5 | 0.042 | 442.3 |

기존 22질의의 합계는 질문 순위 330.4 ms, BM25 2.6 ms였다. 기존 질문 순위에는 선택 파일의 SHA와 반환 인용을 확인하는 비용이 들어간다. E5 질의 시간은 이미 고정한 발췌에 대한 임베딩과 점수 계산을 포함하며, 하이브리드에는 BM25 계산과 융합 비용이 추가된다. 각 범위는 별도 프로세스에서 실행한 단일 실험이다.

## 재현

워크스페이스 도구에서 이미 설치한 Windows x64 CPython 3.12 실행기 경로를 확인한다. 아래 변수에는 로컬 경로를 지정한다. `$scratch`는 워크트리 안의 기존 무시 경로이고 결과 디렉터리는 새 이름을 사용한다.

```powershell
$env:PYTHONPATH = $existingPackageCache
$env:TEMP = $scratch
$env:TMP = $scratch
$env:APPDATA = $scratch
$env:LOCALAPPDATA = $scratch
& $workspacePython -B scripts/evaluate-native-rag-hybrid.py `
  build/nr22-g085/comparison.log "$scratch/experiment" --assets $existingAssetDirectory
```

이 실행의 제품 변경은 없다. 실제 사용자 자료, 외부 서비스, 온라인 다운로드, 시스템 설정 변경을 사용하지 않았다.

| 근거 | SHA-256 |
| --- | --- |
| `build/nr22-g085/comparison.log` | `83b1daa6f6c1de6464a39d231d92f898f2f8f7596a2b525b08b9c49b8367390b` |
| `build/nr22-g085/n036-runtime-639c/runtime.log` | `57fc06ceb09bf73ac7588e962a510cbd77fbb92cb36208c85fc8601625ee49e9` |
| `build/nr22-g085/n036-runtime-639c/experiment/summary.json` | `1996a2e03bb5dc37bc793fb341bbb943fc3d721e3432da52e9ee86fd8b61ab15` |
