"""Build Korean sample DBs deterministically from tracked English examples.

This copies sample files only; no real library or DB is opened for writing.
Every localized field and choice is renamed in the SQL schema AND metadata.
Re-run after tables.py regenerates English sources; unmapped text fails.
"""
from contextlib import closing
import json
from pathlib import Path
import re
import shutil
import sqlite3
from locale_contract import validate_database

HERE = Path(__file__).resolve().parent
LABELS = {
  "Reading list": "\ub3c5\uc11c \ubaa9\ub85d",
  "Guide index": "\uac00\uc774\ub4dc \ubaa9\ub85d",
  "This week": "\uc774\ubc88 \uc8fc",
  "All books": "\ubaa8\ub4e0 \ucc45",
  "All guides": "\ubaa8\ub4e0 \uac00\uc774\ub4dc",
  "All sessions": "\ubaa8\ub4e0 \uc138\uc158",
  "Book": "\ucc45",
  "Author": "\uc800\uc790",
  "Status": "\uc0c1\ud0dc",
  "Genres": "\uc7a5\ub974",
  "Rating": "\ud3c9\uc810",
  "Progress": "\uc9c4\ud589\ub960",
  "Notes": "\uba54\ubaa8",
  "Started": "\uc2dc\uc791\uc77c",
  "Finished": "\uc644\ub3c5",
  "Pages": "\ud398\uc774\uc9c0 \uc218",
  "Pages left": "\ub0a8\uc740 \ud398\uc774\uc9c0",
  "Price": "\uac00\uaca9",
  "Discount": "\ud560\uc778",
  "Owned": "\uc18c\uc7a5 \uc5ec\ubd80",
  "ISBN": "ISBN",
  "Wikipedia": "\uc704\ud0a4\ubc31\uacfc",
  "Bought at": "\uad6c\ub9e4\ucc98",
  "Lent to": "\ub300\uc5ec\ud55c \uc0ac\ub78c",
  "Email": "\uc774\uba54\uc77c",
  "Phone": "\uc804\ud654\ubc88\ud638",
  "Files": "\ud30c\uc77c",
  "Reading notes": "\ub3c5\uc11c \uae30\ub85d",
  "No.": "\ubc88\ud638",
  "Added": "\ucd94\uac00\uc77c",
  "Last modified": "\ub9c8\uc9c0\ub9c9 \uc218\uc815",
  "Topic": "\uc8fc\uc81c",
  "Guide": "\uac00\uc774\ub4dc",
  "Folder": "\ud3f4\ub354",
  "Type": "\uc720\ud615",
  "Order": "\uc21c\uc11c",
  "Minutes": "\uc18c\uc694 \uc2dc\uac04(\ubd84)",
  "Read": "\uc77d\uc74c",
  "Covers": "\uc8fc\uc694 \ub0b4\uc6a9",
  "Day": "\ub0a0\uc9dc",
  "Mood": "\uae30\ubd84",
  "Not started": "\uc77d\uae30 \uc804",
  "Reading": "\uc77d\ub294 \uc911",
  "Gave up": "\uc911\ub2e8",
  "Psychology": "\uc2ec\ub9ac\ud559",
  "Decisions": "\uc758\uc0ac \uacb0\uc815",
  "Design": "\ub514\uc790\uc778",
  "Software": "\uc18c\ud504\ud2b8\uc6e8\uc5b4",
  "Writing": "\uae00\uc4f0\uae30",
  "Productivity": "\uc0dd\uc0b0\uc131",
  "History": "\uc5ed\uc0ac",
  "Fiction": "\uc18c\uc124",
  "Science fiction": "\uacfc\ud559 \uc18c\uc124",
  "Classics": "\uace0\uc804",
  "Memoir": "\ud68c\uace0\ub85d",
  "Mathematics": "\uc218\ud559",
  "Philosophy": "\ucca0\ud559",
  "Science": "\uacfc\ud559",
  "Alex": "\uc54c\ub809\uc2a4",
  "Sam": "\uc0d8",
  "Document": "\ubb38\uc11c",
  "Markdown file": "Markdown \ud30c\uc77c",
  "Basics": "\uae30\ubcf8",
  "Text": "\ud14d\uc2a4\ud2b8",
  "Tables": "\ud45c",
  "Code": "\ucf54\ub4dc",
  "Images": "\uc774\ubbf8\uc9c0",
  "Markdown": "Markdown",
  "Boards": "\ubcf4\ub4dc",
  "Databases": "\ub370\uc774\ud130\ubca0\uc774\uc2a4",
  "Folders": "\ud3f4\ub354",
  "Search": "\uac80\uc0c9",
  "Import": "\uac00\uc838\uc624\uae30",
  "Backup": "\ubc31\uc5c5",
  "Themes": "\ud14c\ub9c8",
  "Shortcuts": "\ub2e8\ucd95\ud0a4",
  "Home": "\ud648",
  "Documents": "\ubb38\uc11c",
  "Markdown files": "Markdown \ud30c\uc77c",
  "Everyday use": "\uc77c\uc0c1 \ud65c\uc6a9",
  "Focused": "\uc9d1\uc911\ud568",
  "Calm": "\ucc28\ubd84\ud568",
  "Tired": "\ud53c\uace4\ud568",
  "Start here": "\uc5ec\uae30\uc11c \uc2dc\uc791",
  "Tables and code": "\ud45c\uc640 \ucf54\ub4dc",
  "Images and files": "\uc774\ubbf8\uc9c0\uc640 \ud30c\uc77c",
  "A Markdown file": "Markdown \ud30c\uc77c \uc608\uc81c",
  "Organize and search": "\uc815\ub9ac\uc640 \uac80\uc0c9",
  "Import and back up": "\uac00\uc838\uc624\uae30 \ubc0f \ubc31\uc5c5",
  "Themes and shortcuts": "\ud14c\ub9c8\uc640 \ub2e8\ucd95\ud0a4",
  "Thinking, Fast and Slow": "\uc0dd\uac01\uc5d0 \uad00\ud55c \uc0dd\uac01",
  "The Design of Everyday Things": "\uc77c\uc0c1\uc801\uc778 \uc0ac\ubb3c\uc758 \ub514\uc790\uc778",
  "The Mythical Man-Month": "\ub9e8\uba3c\uc2a4 \ubbf8\uc2e0",
  "How to Take Smart Notes": "\uc81c\ud154\uce74\uc2a4\ud150",
  "Sapiens": "\uc0ac\ud53c\uc5d4\uc2a4",
  "Atomic Habits": "\uc544\uc8fc \uc791\uc740 \uc2b5\uad00\uc758 \ud798",
  "Deep Work": "\ub525 \uc6cc\ud06c",
  "The Pragmatic Programmer": "\uc2e4\uc6a9\uc8fc\uc758 \ud504\ub85c\uadf8\ub798\uba38",
  "Clean Code": "\ud074\ub9b0 \ucf54\ub4dc",
  "Dune": "\ub4c4",
  "Nineteen Eighty-Four": "1984",
  "To Kill a Mockingbird": "\uc575\ubb34\uc0c8 \uc8fd\uc774\uae30",
  "The Little Prince": "\uc5b4\ub9b0 \uc655\uc790",
  "Educated": "\ubc30\uc6c0\uc758 \ubc1c\uacac",
  "The Elements of Style": "\uc601\uc5b4 \uae00\uc4f0\uae30\uc758 \uc694\uc18c",
  "G\u00f6del, Escher, Bach": "\uad34\ub378, \uc5d0\uc154, \ubc14\ud750",
  "Godel, Escher, Bach": "\uad34\ub378, \uc5d0\uc154, \ubc14\ud750",
  "A Brief History of Time": "\uc2dc\uac04\uc758 \uc5ed\uc0ac",
  "The Old Man and the Sea": "\ub178\uc778\uacfc \ubc14\ub2e4",
  "Meditations": "\uba85\uc0c1\ub85d",
  "The Art of Learning": "\ubc30\uc6c0\uc758 \uae30\uc220",
  "Daniel Kahneman": "\ub300\ub2c8\uc5bc \uce74\ub108\uba3c",
  "Don Norman": "\ub3c8 \ub178\uba3c",
  "Fred Brooks": "\ud504\ub808\ub4dc \ube0c\ub8e9\uc2a4",
  "S\u00f6nke Ahrens": "\uc8c8\ucf00 \uc544\ub80c\uc2a4",
  "Yuval Noah Harari": "\uc720\ubc1c \ud558\ub77c\ub9ac",
  "James Clear": "\uc81c\uc784\uc2a4 \ud074\ub9ac\uc5b4",
  "Cal Newport": "\uce7c \ub274\ud3ec\ud2b8",
  "David Thomas, Andrew Hunt": "\ub370\uc774\ube44\ub4dc \ud1a0\uba38\uc2a4, \uc564\ub4dc\ub8e8 \ud5cc\ud2b8",
  "Robert C. Martin": "\ub85c\ubc84\ud2b8 C. \ub9c8\ud2f4",
  "Frank Herbert": "\ud504\ub7ad\ud06c \ud5c8\ubc84\ud2b8",
  "George Orwell": "\uc870\uc9c0 \uc624\uc6f0",
  "Harper Lee": "\ud558\ud37c \ub9ac",
  "Antoine de Saint-Exup\u00e9ry": "\uc559\ud22c\uc548 \ub4dc \uc0dd\ud14d\uc950\ud398\ub9ac",
  "Tara Westover": "\ud0c0\ub77c \uc6e8\uc2a4\ud2b8\uc624\ubc84",
  "William Strunk Jr., E. B. White": "\uc70c\ub9ac\uc5c4 \uc2a4\ud2b8\ub801\ud06c \uc8fc\ub2c8\uc5b4, E. B. \ud654\uc774\ud2b8",
  "Douglas Hofstadter": "\ub354\uae00\ub7ec\uc2a4 \ud638\ud504\uc2a4\ud0dc\ud130",
  "Stephen Hawking": "\uc2a4\ud2f0\ube10 \ud638\ud0b9",
  "Ernest Hemingway": "\uc5b4\ub2c8\uc2a4\ud2b8 \ud5e4\ubc0d\uc6e8\uc774",
  "Marcus Aurelius": "\ub9c8\ub974\ucfe0\uc2a4 \uc544\uc6b0\ub810\ub9ac\uc6b0\uc2a4",
  "Josh Waitzkin": "\uc870\uc2dc \uc6e8\uc774\uce20\ud0a8",
  "Harbor Street Books, Boston": "\ubcf4\uc2a4\ud134 \ud558\ubc84 \uc2a4\ud2b8\ub9ac\ud2b8 \uc11c\uc810",
  "Corner Books, Portland": "\ud3ec\ud2c0\ub79c\ub4dc \ucf54\ub108 \uc11c\uc810",
  "Familiarity can feel like understanding: pause before deciding when the stakes are high.": "\uc775\uc219\ud568\uc744 \uc774\ud574\ub85c \ucc29\uac01\ud560 \uc218 \uc788\ub2e4. \uc911\uc694\ud55c \uacb0\uc815\uc744 \ub0b4\ub9ac\uae30 \uc804 \uc7a0\uc2dc \uba48\ucdb0 \uc0dd\uac01\ud558\uc790.",
  "A door that needs a sign is a design problem.": "\uc548\ub0b4 \ud45c\uc9c0\uac00 \uc788\uc5b4\uc57c \ud558\ub294 \ubb38\uc5d0\ub294 \ub514\uc790\uc778 \ubb38\uc81c\uac00 \uc788\ub2e4.",
  "Next: chapter two.": "\ub2e4\uc74c\uc740 2\uc7a5.",
  "Shared stories let strangers cooperate.": "\uacf5\uc720\ud558\ub294 \uc774\uc57c\uae30\uac00 \ub0af\uc120 \uc0ac\ub78c\ub4e4\uc758 \ud611\ub825\uc744 \uac00\ub2a5\ud558\uac8c \ud55c\ub2e4.",
  "Make the habit obvious, attractive, easy and satisfying.": "\uc2b5\uad00\uc744 \ubd84\uba85\ud558\uace0 \ub9e4\ub825\uc801\uc774\uba70 \uc26c\uc6b0\uba74\uc11c \ub9cc\uc871\uc2a4\ub7fd\uac8c \ub9cc\ub4e4\uc790.",
  "Block two mornings a week for focus.": "\ub9e4\uc8fc \uc624\uc804 \ub450 \ubc88\uc744 \uc9d1\uc911 \uc2dc\uac04\uc73c\ub85c \ud655\ubcf4\ud558\uc790.",
  "Useful rules, applied too strictly for my taste.": "\uc720\uc6a9\ud55c \uaddc\uce59\uc774\uc9c0\ub9cc \ub0b4 \uc0dd\uac01\uc5d0\ub294 \uc9c0\ub098\uce58\uac8c \uc5c4\uaca9\ud558\ub2e4.",
  "Read the appendices too.": "\ubd80\ub85d\ub3c4 \uc77d\uc790.",
  "What is essential is invisible to the eye.": "\uc911\uc694\ud55c \uac83\uc740 \ub208\uc5d0 \ubcf4\uc774\uc9c0 \uc54a\ub294\ub2e4.",
  "Recommended by the book club.": "\ub3c5\uc11c \ubaa8\uc784\uc5d0\uc11c \ucd94\ucc9c\ubc1b\uc74c.",
  "Omit needless words.": "\ubd88\ud544\uc694\ud55c \ub2e8\uc5b4\ub294 \uc0dd\ub7b5\ud558\uc790.",
  "Slow going; one dialogue a week.": "\ucc9c\ucc9c\ud788 \uc77d\ub294 \uc911. \ub9e4\uc8fc \ub300\ud654 \ud55c \ud3b8\uc529.",
  "A few pages before bed.": "\uc7a0\uc790\uae30 \uc804 \uba87 \ud398\uc774\uc9c0\uc529."
}
# The column named Finished is a date, while the option Finished means read.
COLUMN_OVERRIDES = {"Finished": "\uc644\ub3c5\uc77c"}
PROTECTED_TYPES = {"number", "date", "rating", "progress", "checkbox", "currency", "barcode",
                   "url", "email", "phone", "note", "auto_number", "formula", "created_time", "modified_time"}
TARGETS = [
    ("src/07a-reading-list.sqlite", "src/ko/07a-reading-list.sqlite"),
    ("src/07b-guide-index.sqlite", "src/ko/07b-guide-index.sqlite"),
    ("assets/tables/reading-week.sqlite", "assets-ko/tables/reading-week-ko.sqlite"),
]
def translated(value):
    return LABELS[value]

def quote(name):
    return '"' + name.replace('"', '""') + '"'

def localize(source, target):
    target.parent.mkdir(parents=True, exist_ok=True)
    if target.exists():
        raise FileExistsError(target)
    shutil.copyfile(source, target)
    with closing(sqlite3.connect(target)) as db, db:
        tables = db.execute("SELECT id,name FROM _tables").fetchall()
        for table_id, table in tables:
            name = translated(table)
            fields = db.execute("SELECT id,name,type,options,description FROM _fields WHERE table_id=? ORDER BY position",
                                (table_id,)).fetchall()
            field_names = {old: COLUMN_OVERRIDES.get(old, translated(old)) for _,old,_,_,_ in fields}
            db.execute(f"ALTER TABLE {quote(table)} RENAME TO {quote(name)}")
            db.execute("UPDATE _tables SET name=? WHERE id=?", (name, table_id))
            for fid, old, kind, options, desc in fields:
                new = field_names[old]
                if old != new:
                    db.execute(f"ALTER TABLE {quote(name)} RENAME COLUMN {quote(old)} TO {quote(new)}")
                opts = json.loads(options)
                for option in opts.get("options", []):
                    option["name"] = translated(option["name"])
                if "formula" in opts:
                    opts["formula"] = re.sub(r"\{([^{}]+)\}", lambda m: "{" + field_names[m.group(1)] + "}", opts["formula"])
                db.execute("UPDATE _fields SET name=?,table_name=?,options=?,description=? WHERE id=?",
                           (new,name,json.dumps(opts,ensure_ascii=False,separators=(",",":")),translated(desc) if desc else desc,fid))
                if kind in PROTECTED_TYPES:
                    continue
                for rid,value in db.execute(f"SELECT id,{quote(new)} FROM {quote(name)}").fetchall():
                    if value is None or value == "":
                        continue
                    if kind in {"multi_select","person"}:
                        value = json.dumps([translated(v) for v in json.loads(value)],ensure_ascii=False,separators=(",",":"))
                    elif kind == "attachment":
                        entries = json.loads(value)
                        for entry in entries:
                            assert entry["path"] == ".assets/guides/reading/design-highlights.md"
                            entry["path"] = ".assets/guides/reading/design-highlights-ko.md"
                            entry["name"] = "\ub514\uc790\uc778 \ud575\uc2ec \ub0b4\uc6a9.md"
                        value = json.dumps(entries,ensure_ascii=False,separators=(",",":"))
                    elif kind in {"text", "single_select", "location"}:
                        value = translated(value)
                    else:
                        raise ValueError(f"Unhandled sample field type: {kind}")
                    db.execute(f"UPDATE {quote(name)} SET {quote(new)}=? WHERE id=?", (value,rid))
            for vid, view, config in db.execute("SELECT id,name,config FROM _views WHERE table_id=?", (table_id,)).fetchall():
                view_config = json.loads(config)
                # The original three views have no name-based filters or groups.
                # Field-id keyed widths/sorts remain unchanged.
                assert not view_config["filter"]["conds"] and not view_config["groups"]
                db.execute("UPDATE _views SET table_name=?,name=? WHERE id=?", (name,translated(view),vid))
    validate_database(source,target)

if __name__ == "__main__":
    # Avoid overwriting existing outputs; regeneration is an explicit new-file step.
    import argparse
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-root",type=Path,required=True)
    args=parser.parse_args()
    for source,target in TARGETS:
        localize(HERE/source,args.output_root/target)
        print(target)
