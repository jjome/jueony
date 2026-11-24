# NR-22 N036 — 오프라인 임베딩·하이브리드 입력 준비

기준 `35045e6c4fad7d21a5883cfaa24563507a9c2a87`의 합성 코퍼스를 사용했다. 네이티브 테스트는 SHA를 확인한 합성 파일에서 기존 BM25와 동일한 문단·셀·줄을 내보낸다. 후속 입력은 민원 업무 140개 발췌 / 19질의, 임시 회의록 포함 159개 / 2질의, 재난 대응 업무 65개 / 1질의, 별도 시설 변형 8개 / 6질의다. 같은 발췌라도 범위 사이에 중복이 있을 수 있다. 모델 입력에는 선택된 발췌와 질의만 넣고 정답표는 오프라인 집계에만 사용한다.

## 확인한 로컬 조건

| 구성 | 확인값 |
| --- | --- |
| 로컬 모델 | `model_qint8_avx512_vnni.onnx` · SHA-256 `dd476dd0c2514e9b9be83aeb3853fac0763e0bdf4a71645407587d77c48a2d88` |
| 토크나이저 | `tokenizer.json` · SHA-256 `0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39` |
| 설치 캐시 | ONNX Runtime 1.23.2 · tokenizers 0.22.1 · NumPy 2.5.5 |
| 실제 실행기 | LLVM-MinGW에 포함된 AMD64 Python 3.14.5 |
| 실패 원인 | `_multiarray_umath.cp312-win_amd64.pyd`를 CPython 3.14에서 가져오지 못함. 종료 코드 1, `ModuleNotFoundError: numpy._core._multiarray_umath` |

후속 실행에는 Windows x64의 호환 CPython 3.12 실행기, 위 설치 캐시를 가리키는 `PYTHONPATH`, 해시가 일치하는 로컬 모델·토크나이저가 필요하다. Python과 패키지의 가져오기를 먼저 확인한 뒤 기존 스크립트의 CPU 제공자 경로를 실행한다. 이번 조사에서 호환 실행기를 확인하지 못해 임베딩·하이브리드의 Top 1, 최신 판본, 무답, 추론 비용은 측정되지 않았다. 외부 네트워크·모델 다운로드·실사용 자료는 사용하지 않았다.

## 재현

```powershell
$env:JUEONY_N036_EXPORT = '1'
cargo test --locked --offline --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --test native_rag_corpus `
  -- --nocapture --test-threads=1 *> build/n036-export.log
Remove-Item Env:JUEONY_N036_EXPORT

# 현재 Python 3.14에서도 입력 고정만 실행할 수 있다.
& $installedPython -I -B scripts/evaluate-native-rag-hybrid.py build/n036-export.log build/n036-fixed

# 호환 CPython 3.12를 확인한 뒤 기존 로컬 캐시만 사용한다.
$env:PYTHONPATH = $existingPackageCache
& $python312 -B scripts/evaluate-native-rag-hybrid.py build/n036-export.log build/n036-run --assets $existingAssetDirectory
```

미리 정한 실험 규칙은 E5 코사인 0.80 이상, 최대 64개 발췌, 그리고 BM25와 E5 양쪽에 있는 발췌의 reciprocal rank fusion(`k=60`)이다. 후속 실행은 범위별 모델 로딩·색인·질의·융합 시간과 최대 작업 집합을 저장한다. 이 설정의 실사용 적합성은 평가하지 않았다.

## 이번 실행의 근거

Windows 표적 시험 5개가 통과했다. 고정 코퍼스 Top 1은 기존 질문 순위와 BM25 각각 13/18, 최신 판본은 3/4와 1/4, 무답 오탐은 0/4와 3/4였다. 입력 준비를 두 번 실행해 네 입력 해시와 요약 해시가 동일함을 확인했다. 합성 순위 배열로 융합의 교집합·순서, 정답 발췌 집계도 확인했다.

| 근거 (`build/nr22-g085`) | SHA-256 |
| --- | --- |
| `comparison.log` | `83b1daa6f6c1de6464a39d231d92f898f2f8f7596a2b525b08b9c49b8367390b` |
| `n036-runtime-abi.log` | `2f8ade2edb80bdac6b2e744f115a03cd377a5ec47d37f13944e6712a83a45ac1` |
| `n036-inputs-recheck/summary.json` | `dae4e6b6c9bedb6a84896136ed10613bd15d487400962b7a62b59707b77a1b41` |
