---
name: atonacht
description: Read, search, edit and organize the user's Atonacht notes library (documents, Markdown notes, boards, databases — 数据库) with the `atonacht-cli` command line tool. Use it whenever a task touches the user's notes or knowledge base — "my notes", "my library", "Atonacht", 笔记, 笔记库, 文档库, 知识库, 周报, 会议纪要, 待办, 数据库 — to find or summarize something in them, write a new note, update or reorganize existing ones, collect todos, query or fill a data table, draw a diagram on a board, or read, answer and resolve the comments the user left on a document (评论, 批注, "address my comments", "处理批注"). Edit the library through `atonacht-cli`, not by writing its files directly.
---

# Atonacht: the user's notes library

Atonacht keeps notes as plain files in the folders the user opened in it:
`.xml` documents, `.md` notes, `.excalidraw` boards and `.sqlite` 数据库. The
user edits them in the app; you work on the same files with `atonacht-cli`, which
keeps them valid, rewrites links when a document moves, keeps every replaced
text as a version, and refuses to overwrite a change made since you read.

## First: is `atonacht-cli` there?

Run `atonacht-cli version`. If it is not found, it ships inside the Atonacht app:

- **macOS**: ask the user to click Settings › Agent › Install Command (设置 › Agent › 安装命令行工具) in
  Atonacht (it links `atonacht-cli` into `~/.local/bin`), or do it yourself:
  `mkdir -p ~/.local/bin && ln -sf /Applications/Atonacht.app/Contents/MacOS/atonacht-cli ~/.local/bin/atonacht-cli`
  (the app may be in `~/Applications` instead). If `~/.local/bin` is not on
  the PATH, add `export PATH="$HOME/.local/bin:$PATH"` to `~/.zshrc` (or the
  user's shell profile) and call `~/.local/bin/atonacht-cli` until a new shell.
- **Windows**: the installer puts `atonacht-cli.exe` on the user's PATH (open a new
  terminal); otherwise it is in the install folder beside `atonacht.exe`,
  `%LOCALAPPDATA%\Programs\Atonacht\` by default.
- **Linux**: `bin/atonacht-cli` in the `.tar.gz` package; the AppImage runs it when
  called through a link named `atonacht-cli` (`ln -sf /path/to/atonacht-cli-md-*.AppImage ~/.local/bin/atonacht-cli`).
- No Atonacht, or an app without `atonacht-cli` in it: ask the user to download
  the latest Atonacht from https://github.com/pham-noah/atonacht-revival and open it once.

Then `atonacht-cli ls` lists the folders the app has open: you are set.

## Commands

```
atonacht-cli ls [FOLDER] [-r] [--kind doc|md|board|table]   what is there (no folder: the top folders)
atonacht-cli find WORDS… [--in FOLDER]        documents holding every word, with matching blocks and refs
atonacht-cli outline DOC                      headings with refs and sizes: read this before a long document
atonacht-cli read DOC#REF --section           one section (refs look like #3~k7f2); the whole: atonacht-cli read DOC
atonacht-cli blocks DOC --kind todo --undone  blocks by kind, text, state
atonacht-cli new TITLE [--in FOLDER] --md '…' a new document from Markdown (--kind md|board|table)
atonacht-cli insert DOC --end-of HEADING --md '…'   add to a section (or --after REF, --start, --end)
atonacht-cli replace DOC#REF --section --md '…'     rewrite a block or a heading's section
atonacht-cli set DOC#REF --text '…' | --done  change one block
atonacht-cli run script.js                    a JavaScript script against `lib`: many steps, one transaction
atonacht-cli folders add PATH                 put a folder in the app's sidebar (where it is); folders remove NAME
atonacht-cli open DOC#REF                     show the user a document in the app, at that block
```

Paths start at a top folder's name (`Atonacht.md/工作/周报`, extension optional);
a title only one document has works too. New content is Markdown;
`[[path or title]]` links another document. Reads print the document's
**rev**: pass it back with `--expect-rev REV` when you write. Every write
takes `--dry-run`. Use `atonacht-cli run` instead of many commands when the steps
do not need your judgement in between.

**数据库.** Rows have ids (`r12`); values are text as the app shows them and
are written as if pasted.

```
atonacht-cli table 书单                                      tables, views, fields and rows
atonacht-cli table 书单 --view 在读 --where '评分 >= 8' --sort 评分:desc --fields 书名,评分
atonacht-cli table 书单 --group 状态 --stats --as md         grouped, with each column's 统计
atonacht-cli table add 书单 --set 书名=三体 --set 状态=在读
atonacht-cli table update 书单 --where '状态 = 想读' --set 状态=在读 --dry-run
atonacht-cli table delete 书单 r12
atonacht-cli table field add 书单 评分 --type rating          fields, views, tables: atonacht-cli help table
```

**评论 (comments) and 批注.** The user selects words in Atonacht and comments
on them; you read the open comments, make the change each asks for, reply
under your own name and resolve it:

```
atonacht-cli comments 周报                    open comments: id, the block ref, the words, every reply
atonacht-cli comments --in 项目               every document's in a folder (none: the whole library); --status all
atonacht-cli read 周报#2~xs96                 the block a comment is on (refs are in the listing)
atonacht-cli comment reply 周报 cl9w7ikg5flx2 '已改：补上了延误原因' --author Claude
atonacht-cli comment solve 周报 cl9w7ikg5flx2 --author Claude
atonacht-cli comment 周报#2 '这个数字有出处吗？' --quote 两周 --author Claude   a comment of your own on those words
```

Always pass `--author` with your own name (Claude, Codex…), so the user can
tell your replies from theirs. Read `references/guide.md`, "Comments", before
working through someone's comments.

For everything else (the script API, conditions and date ranges, boards,
history, imports) read `references/guide.md` next to this file, or run
`atonacht-cli guide`; `atonacht-cli help COMMAND` shows one command.

## Working in someone's library

These are the user's own notes; they may have the app open while you work.

- Read before you write: `outline`, then only the sections you need.
- Prefer adding over rewriting. Do not delete, move, rename, restore or
  rewrite whole sections of existing documents unless the user asked for it.
- For a change across several documents, or a large one, run it with
  `--dry-run` first and show the user the diff when it is not clearly what they asked.
- Put new documents where the user said; if they did not say, where related
  documents are, and tell them where.
- After writing, tell the user what changed: the paths, and what was added or changed.
- If you got it wrong, undo it. With the folder's Git history on (the output says "recorded in Git <commit>"): `atonacht-cli revert <commit>` undoes your whole round; `atonacht-cli log` lists rounds. Otherwise: `atonacht-cli history DOC`, then `atonacht-cli restore DOC 1`. "not recorded" means the folder keeps no history: tell the user Atonacht can record agents' changes (`atonacht-cli git on`, or Atonacht's prompt); do not turn it on yourself unless asked.
- On `stale_ref`, `stale_rev` or `conflict` the document changed since you read
  it (the user may be typing in it): read it again and redo the edit; never force it.
- Never write the library's files directly, and leave its `.atonacht-cli/` folder alone.
