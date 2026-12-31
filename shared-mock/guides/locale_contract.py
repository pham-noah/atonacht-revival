"""Fail-closed structural checks for the Korean bundled guide sources.

A language bundle must be complete before build.py writes any output. This
checks structure and executable references, not the quality of prose.
"""
from collections import Counter
from contextlib import closing
import json
from pathlib import Path
import re
import sqlite3
import xml.etree.ElementTree as ET

HANGUL = re.compile(r"[가-힣]")
WORDS = re.compile(r"[A-Za-z]+")
PLACEHOLDER = re.compile(r"\{\{([^{}]+)\}\}")
TEXT_ATTRIBUTES = {"caption", "name"}
CODE_TAGS = {"code", "pre", "latex"}
# Only presentation labels in the built-in Mermaid examples may change.
MERMAID_LABELS = {'flowchart LR': {'A[Write]': 'A[글쓰기]', 'B{Ready?}': 'B{준비 완료?}', '-- Yes -->': '-- 예 -->', 'C[Publish]': 'C[게시]', '-- No -->': '-- 아니요 -->', 'D[Revise]': 'D[수정]'}, 'sequenceDiagram': {'as You': 'as 사용자', 'Open a note': '메모 열기', 'Show it': '내용 표시', 'Type': '입력하기', 'Saved after a short pause': '잠시 후 자동 저장'}, 'gantt': {'Release plan': '출시 계획', 'section Build': 'section 구현', 'Write the code': '코드 작성', 'Write the guides': '가이드 작성', 'section Ship': 'section 출시', 'Release :': '출시 :'}, 'pie title Time this week': {'Time this week': '이번 주 시간', 'Writing': '글쓰기', 'Reading': '독서', 'Tidying': '정리'}, 'mindmap': {'    Write': '    작성', 'Paragraphs': '문단', 'Tables': '표', '    Draw': '    그리기', 'Boards': '보드', 'Mermaid diagrams': 'Mermaid 다이어그램'}, 'stateDiagram-v2': {'Draft': '초안', 'Review': '검토', 'share': '공유', 'edit': '수정', 'publish': '게시'}, 'journey': {'Writing a note': '메모 작성', 'section Start': 'section 시작', 'Open the app': '앱 열기', 'Find the folder': '폴더 찾기', 'section Write': 'section 작성', 'Type:': '입력하기:', ' Me': ' 나'}, 'timeline': {'My year': '한 해', 'Spring': '봄', 'Start a diary': '일기 쓰기 시작', 'Summer': '여름', 'Sort the travel notes': '여행 메모 정리', 'Draw the route': '경로 그리기', 'Autumn': '가을', 'Write reading notes': '독서 기록 작성'}, 'quadrantChart': {'What to do first': '먼저 할 일', 'Low effort': '노력 적음', 'High effort': '노력 많음', 'Low value': '가치 낮음', 'High value': '가치 높음', 'Outline': '개요 작성', 'Rewrite': '다시 쓰기', 'Typos': '오타 수정'}, 'xychart-beta': {'Words per day': '하루 단어 수', '[Mon, Tue, Wed, Thu, Fri]': '["월", "화", "수", "목", "금"]', '"Words"': '"단어 수"'}}

def localize_mermaid(code):
    replacements = MERMAID_LABELS.get(code.splitlines()[0], {})
    for old, new in replacements.items():
        code = code.replace(old, new)
    return code

# Unlike shared screenshots, these assets contain text/data a reader opens.
# A fully Korean guide must point to the localized copies.
LOCAL_ASSETS = {
    "assets/guides/atonacht-cheatsheet.pdf": "assets/guides/atonacht-cheatsheet-ko.pdf",
    "assets/guides/reading/design-highlights.md": "assets/guides/reading/design-highlights-ko.md",
    "assets/guides/meeting-notes.md": "assets/guides/meeting-notes-ko.md",
    "assets/guides/tables/reading-week.sqlite": "assets/guides/tables/reading-week-ko.sqlite",
}
LOCAL_DATABASE_LABELS = {"table": ("This week", "이번 주"), "view": ("All sessions", "모든 세션")}


class GuideValidationError(ValueError):
    pass


def require(condition, message):
    if not condition:
        raise GuideValidationError(message)


def source_files(directory):
    return {p.name: p for p in directory.iterdir() if p.is_file() and not p.name.startswith(".")} if directory.is_dir() else {}


def placeholders(source):
    """Button labels are translatable; action, URL and color are not."""
    result = []
    for item in PLACEHOLDER.findall(source):
        if item.startswith("button:"):
            parts = item.removeprefix("button:").split("|")
            require(len(parts) == 4, f"invalid button placeholder: {item}")
            result.append(("button", parts[0], parts[1], parts[3]))
        else:
            result.append((item,))
    return Counter(result)


def validate_xml(english, korean, name):
    try:
        en, ko = ET.fromstring("<root>" + english + "</root>"), ET.fromstring("<root>" + korean + "</root>")
    except ET.ParseError as error:
        raise GuideValidationError(f"{name}: malformed XML: {error}") from error
    require(HANGUL.search(korean), f"{name}: contains no Korean")
    require(placeholders(english) == placeholders(korean), f"{name}: placeholder actions or references changed")

    def walk(a, b, path, mermaid=False):
        mermaid = mermaid or (a.tag == "pre" and a.get("lang") == "mermaid")
        require(a.tag == b.tag and len(a) == len(b), f"{name}:{path}: block/inline structure changed")
        require(a.attrib.keys() == b.attrib.keys(), f"{name}:{path}: attributes changed")
        for key in a.attrib:
            if key in ("src", "path") and a.attrib[key] in LOCAL_ASSETS:
                require(b.attrib[key] == LOCAL_ASSETS[a.attrib[key]], f"{name}:{path}: missing localized asset reference")
            elif a.tag == "datatable" and key in LOCAL_DATABASE_LABELS:
                old, new = LOCAL_DATABASE_LABELS[key]
                require(a.attrib[key] == old and b.attrib[key] == new, f"{name}:{path}: localized database {key} mismatch")
            elif key not in TEXT_ATTRIBUTES:
                require(a.attrib[key] == b.attrib[key], f"{name}:{path}: {key} changed")
        if a.tag == "whiteboard":
            validate_board(a.text, b.text, f"{name}:{path}")
        if a.tag in CODE_TAGS:
            expected = localize_mermaid(a.text) if mermaid and a.tag == "code" and a.text else a.text
            require(expected == b.text, f"{name}:{path}: code or formula changed")
        for where, old, new in (("text", a.text, b.text), ("tail", a.tail, b.tail)):
            # The code block's own text is checked above; its following prose is not code.
            if where == "text" and a.tag in CODE_TAGS:
                continue
            old, new = (old or "").strip(), (new or "").strip()
            plain = PLACEHOLDER.sub("", old)
            require(not (old == new and len(WORDS.findall(plain)) >= 6),
                    f"{name}:{path}: unchanged English prose ({where}): {old[:80]}")
        for i, (x, y) in enumerate(zip(a, b)):
            walk(x, y, f"{path}/{x.tag}[{i}]", mermaid)
    walk(en, ko, "")


def validate_markdown(english, korean, name):
    require(HANGUL.search(korean) and english != korean, f"{name}: missing Korean example")
    require(placeholders(english) == placeholders(korean), f"{name}: placeholders changed")
    require(english.count("```") == korean.count("```"), f"{name}: code fences changed")
    links = lambda text: Counter(re.findall(r"\]\(([^)]+)\)", text))
    require(links(english) == links(korean), f"{name}: links changed")


def validate_board(english, korean, name):
    en, ko = json.loads(english), json.loads(korean)
    a, b = en["elements"], ko["elements"]
    require(Counter(e["type"] for e in a) == Counter(e["type"] for e in b), f"{name}: board element types/count changed")
    require(any(HANGUL.search(str(e.get("text", ""))) for e in b), f"{name}: board contains no Korean text")
    for original, localized in zip(a, b, strict=True):
        if original["type"] == "text":
            require(HANGUL.search(localized.get("text", "")), f"{name}: untranslated board label")
            ignored = {"text", "originalText"}
            require({k: v for k, v in original.items() if k not in ignored} ==
                    {k: v for k, v in localized.items() if k not in ignored},
                    f"{name}: text geometry or bindings changed")
        elif original["type"] == "frame" and original.get("name"):
            require(HANGUL.search(localized.get("name", "")), f"{name}: untranslated frame label")
            require({k: v for k, v in original.items() if k != "name"} ==
                    {k: v for k, v in localized.items() if k != "name"}, f"{name}: frame geometry changed")
        else:
            require(original == localized, f"{name}: non-text element changed")
    require(en.get("files", {}).keys() == ko.get("files", {}).keys(), f"{name}: board file references changed")


def database_signature(path):
    with closing(sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        require(db.execute("PRAGMA integrity_check").fetchone() == ("ok",), f"{path.name}: SQLite integrity failure")
        table_names = [row[0] for row in db.execute("SELECT DISTINCT table_name FROM _fields")]
        signature, note_links, visible = [], Counter(), []
        for table in table_names:
            visible.append(table)
            fields = db.execute("SELECT name, type FROM _fields WHERE table_name=? ORDER BY position", (table,)).fetchall()
            quote = lambda ident: '"' + ident.replace('"', '""') + '"'
            row_count = db.execute(f"SELECT count(*) FROM {quote(table)}").fetchone()[0]
            signature.append((tuple(kind for _, kind in fields), row_count))
            for field, kind in fields:
                visible.append(field)
                if kind == "note":
                    for value, in db.execute(f"SELECT {quote(field)} FROM {quote(table)} WHERE {quote(field)} LIKE ?", ("{{%",)):
                        note_links.update(placeholders(value))
        return signature, note_links, visible


def validate_database(english, korean):
    en, en_links, _ = database_signature(english)
    ko, ko_links, visible = database_signature(korean)
    require(Counter(en) == Counter(ko), f"{korean.name}: database field types/order or row counts changed")
    require(en_links == ko_links, f"{korean.name}: linked guide placeholders changed")
    require(any(HANGUL.search(value) for value in visible), f"{korean.name}: database labels contain no Korean")


def validate_korean_sources(english_dir: Path, korean_dir: Path, *, check_assets=True):
    en, ko = source_files(english_dir), source_files(korean_dir)
    require(bool(en), "English guide source directory is empty")
    missing, extra = sorted(en.keys() - ko.keys()), sorted(ko.keys() - en.keys())
    require(not missing and not extra, f"Korean guide bundle incomplete: missing={missing}; extra={extra}")
    for name in sorted(en):
        a, b = en[name], ko[name]
        if a.suffix == ".sqlite":
            validate_database(a, b)
        else:
            old, new = a.read_text(encoding="utf-8"), b.read_text(encoding="utf-8")
            if a.suffix == ".xml":
                validate_xml(old, new, name)
            elif a.suffix == ".md":
                validate_markdown(old, new, name)
            elif a.suffix == ".excalidraw":
                validate_board(old, new, name)
            else:
                raise GuideValidationError(f"{name}: unsupported guide format")
    assets = english_dir.parent / "assets"
    localized_assets = english_dir.parent / "assets-ko"
    for old, new in (LOCAL_ASSETS.items() if check_assets else []):
        source, target = assets / old.removeprefix("assets/guides/"), localized_assets / new.removeprefix("assets/guides/")
        require(target.is_file(), f"missing Korean guide asset: {target}")
        require(source.read_bytes() != target.read_bytes(), f"untranslated guide asset: {target}")
        if source.suffix == ".sqlite":
            validate_database(source, target)
        elif source.suffix == ".md":
            validate_markdown(source.read_text(encoding="utf-8"), target.read_text(encoding="utf-8"), target.name)
        elif source.suffix == ".pdf":
            require(target.read_bytes().startswith(b"%PDF-"), f"invalid PDF guide asset: {target}")
    return len(ko)
