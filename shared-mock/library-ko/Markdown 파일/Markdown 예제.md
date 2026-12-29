# 일반 Markdown 파일

이 페이지는 문서 폴더의 일반 `.md` 파일입니다. 어느 Markdown 편집기에서도 열 수 있으며 Atonacht는 원래 위치에서 편집합니다. 변경하지 않은 줄은 그대로 유지됩니다.

## 목록

- 제목은 `#`으로 시작합니다
- 목록은 `-`, `*` 또는 `1.`로 시작합니다
  - 들여써서 하위 목록을 만드세요
- [x] 할 일은 GitHub Flavored Markdown(GFM)의 확장 기능입니다
- [ ] 이 항목을 완료로 표시해 보세요

> 인용은 `>`로 시작합니다.

## 코드

```python
def greet(name):
    return f"Hello, {name}!"
```

## 다이어그램

언어가 `mermaid`인 코드 블록은 GitHub 또는 Obsidian처럼 다이어그램으로 표시됩니다. 파일에서는 일반 코드 블록으로 유지되므로 Mermaid를 표시하지 않는 편집기에서는 코드가 보입니다.

```mermaid
flowchart LR
    A[Markdown으로 작성] --> B{다이어그램이 필요한가?}
    B -- 예 --> C[Mermaid 코드 블록 추가]
    B -- 아니요 --> D[계속 작성]
```
