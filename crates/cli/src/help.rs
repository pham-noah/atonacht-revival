//! `atonacht-cli help` and `atonacht-cli help COMMAND`: the overview, and each command
//! with its options and an example, so an agent need not read the whole
//! guide (`atonacht-cli guide`) to call one.

use crate::fail::{R, fail};

pub const HELP: &str = "atonacht-cli — read, search, edit and script a Atonacht library

  atonacht-cli ls [FOLDER] [-r] [--kind doc|md|board|table|folder] [--sort path|place|modified|created|title] [--paths]
  atonacht-cli find WORDS… [--in FOLDER] [--limit N]
  atonacht-cli outline DOC                      headings with refs and sizes
  atonacht-cli read DOC[#REF] [--section] [--as md|text|xml|json] [--max-chars N]
  atonacht-cli blocks DOC[#REF] [--kind K] [--grep TEXT] [--done|--undone]
  atonacht-cli links DOC                        mentions out of and into DOC
  atonacht-cli path DOC|FOLDER [--relative]     where it is on disk (Atonacht's 复制路径)
  atonacht-cli check                            broken links, unreadable files, unused assets

  atonacht-cli new TITLE [--in FOLDER | --child-of DOC] [--md TEXT|-] [--kind doc|md|board|table] [--open]
  atonacht-cli mkdir NAME [--in FOLDER]
  atonacht-cli insert DOC [--after|--before|--into|--end-of REF | --start | --end] --md TEXT|-
  atonacht-cli replace DOC#REF [--section] --md TEXT|-
  atonacht-cli delete DOC#REF [--section]
  atonacht-cli move DOC#REF --after|--before|--into REF [--section]
  atonacht-cli set DOC#REF [--text TEXT] [--done|--undone] [--kind K] [--seq-auto|--no-seq-auto] [--align A] [--bg C] [--color C] [--highlight C] [--wrap|--nowrap COLS]
  atonacht-cli replace-text DOC FIND WITH [--regex]   查找和替换 › 全部替换
  atonacht-cli tidy-spacing DOC                 整理本文空格
  atonacht-cli comments [DOC] [--in FOLDER] [--status open|solved|all]   评论: a page's, or every page's
  atonacht-cli comment DOC#REF TEXT [--quote PHRASE] | atonacht-cli comment DOC --page TEXT   a new one
  atonacht-cli comment reply|edit|react|solve|reopen|delete DOC ID …   answer, react, settle or remove one
  atonacht-cli rename ITEM TITLE | atonacht-cli rm ITEM…   ITEM: a document, or a folder (FOLDER/)
  atonacht-cli mv ITEM… FOLDER | atonacht-cli mv ITEM --before|--after ITEM | --start | --end [--in FOLDER]
  atonacht-cli duplicate ITEM [TITLE]           a copy beside it (\"TITLE 副本\")
  atonacht-cli pin|unpin ITEM…                  the sidebar's 置顶 list
  atonacht-cli lock|unlock ITEM…                locked: no change to it (or in it) until unlocked
  atonacht-cli info ITEM                        文档信息: where, times, 字数, size
  atonacht-cli props DOC [--icon E] [--cover FILE] [--width W] [--reading on|off] [--refs on|off] …
  atonacht-cli export DOC --to FILE.md|FILE.svg [--all] [--force]   下载为

  atonacht-cli table DOC[#REF] [--view V] [--where 'F OP V']…   a 数据库's rows, filtered
  atonacht-cli table add|update|delete|import …  rows;  table field|view|new|rename|remove … its shape
  atonacht-cli board DOC[#REF]                  a 画板's elements; board add|rm|set|align|group|… 
  atonacht-cli history DOC [VERSION]            saved versions, or what changed since one
  atonacht-cli log [DOC]                        the folder's Git history: who changed what, when
  atonacht-cli revert COMMIT                    undo one recorded change (an agent's round)
  atonacht-cli git on|off|always on|off|status  record changes in Git (to see and undo them)
  atonacht-cli history save|label|delete|copy DOC …   版本历史's buttons
  atonacht-cli restore DOC VERSION              put a document back as it was
  atonacht-cli trash [purge NAME…|empty] | atonacht-cli untrash NAME…   the trash
  atonacht-cli import PATH… [--in FOLDER]       files, a folder of notes, 思源笔记
  atonacht-cli settings [--trash-days N] [--history-limit N]   a top-level folder's settings
  atonacht-cli assets [clean [NAME…]]           pictures and files no document uses

  atonacht-cli folders [add PATH | remove NAME | rename NAME NEW | order NAME…]   the sidebar's top-level folders
  atonacht-cli open DOC[#REF] | --folder F | --trash   show it in Atonacht, at that block
  atonacht-cli window front|fullscreen|center|size WxH|move X,Y|maximize|minimize|status   Atonacht's window

  atonacht-cli run [FILE|-] [-e CODE]           a JavaScript script, as one transaction
  atonacht-cli call OP [JSON]                   any operation by name (what run's lib calls)
  atonacht-cli batch [JSON|-]                   several operations as one commit
  atonacht-cli mcp                              serve these as MCP tools on stdio
  atonacht-cli guide                            the full guide for agents (script API included)
  atonacht-cli guide import [--in FOLDER] [--lang zh|en|ko]   the 开始指南 as a new folder
  atonacht-cli help COMMAND                     one command in detail

Writes take --dry-run (show the diff, write nothing) and --expect-rev REV. A
write that would change nothing fails (no_match, no_change) and writes nothing.
Paths start with a top-level folder: the first part is one of the folders Atonacht
has open on this computer (`atonacht-cli ls` lists them), e.g. Atonacht Notes/工作/周报.
DOC is such a path (extension optional), a path or title only one document
has, or an id. REF is what outline/blocks print (#3~k7f2: position and
fingerprint), a position (#2.1) or a heading's text. New things go to the
--in folder, else the first folder. Global: --library DIR (that folder on its
own, paths starting in it), --json (or --format json): output and errors as
JSON. Exit codes: 0 done; 2 usage, bad_args; 3 not_found,
no_match, no_change, ambiguous, bad_ref, stale_ref;
4 stale_rev, conflict; 1 the rest (io, confirm, exists, bad_kind…).

atonacht-cli ships inside Atonacht (https://github.com/pham-noah/atonacht-revival). On macOS, Settings › 连接
Agent › 安装命令行工具 links it into ~/.local/bin (or link
/Applications/Atonacht.app/Contents/MacOS/atonacht-cli there yourself); the Windows installer
puts it on the PATH; on Linux it is bin/atonacht-cli
in the .tar.gz, and the AppImage runs it when called as atonacht-cli. The agent
skill: npx skills add pham-noah/atonacht-revival.";

/// (names, usage and notes).
const COMMANDS: &[(&[&str], &str)] = &[
    (&["ls"], "atonacht-cli ls [FOLDER] [-r] [--kind doc|md|board|table|folder] [--sort path|place|modified|created|title] [--paths]

Lists a folder; with none, the top-level folders: those Atonacht has open, where each
is on disk and whether it opens (two of one name: use its key, which --json
shows, as the first part of a path). -r goes into subfolders. Each line:
path, [kind], last modified. --sort place: the sidebar's order (as dragged);
modified and created: newest first; the default is by path. --paths: only
each one's name as other commands take it (no extension, no date), one a line;
--json gives it as arg.

  atonacht-cli ls 工作 -r --kind doc
  atonacht-cli ls 工作 --kind doc --paths | while read -r d; do atonacht-cli outline \"$d\"; done"),
    (&["find", "search"], "atonacht-cli find WORDS… [--in FOLDER] [--limit N]

Documents holding every word (any case) in their title or text, best first,
each with up to 5 matching blocks and their refs. Default limit 20.

  atonacht-cli find 季度 预算 --in 工作"),
    (&["outline"], "atonacht-cli outline DOC

The document's rev, size and headings, each with its ref, level, seq_auto
(whether it numbers itself) and section size; a document without headings
lists its top-level blocks instead. Read this before reading or editing a
long document.

  atonacht-cli outline 周报"),
    (&["read", "cat"], "atonacht-cli read DOC[#REF] [--section|--no-heading] [--as md|text|xml|json] [--max-chars N]

The document (or the block REF; --section: the heading and its section;
--no-heading: the section without its heading) as
Markdown, plain text, DocxXML or JSON blocks. Prints at most 40000
characters unless --max-chars says otherwise (0: everything).

  atonacht-cli read 周报#'本周进展' --section"),
    (&["blocks"], "atonacht-cli blocks DOC[#REF] [--kind K] [--grep TEXT] [--done|--undone]

Blocks with ref, kind and text, filtered: --kind text|h1…h9|heading|bullet|
ordered|todo|code|quote|callout|table|image|board|datatable…, --grep (any
case), --done / --undone for todos. With #REF, only that block and its children.
A heading also carries level and seq_auto (whether it numbers itself).

  atonacht-cli blocks 发布计划 --kind todo --undone"),
    (&["links"], "atonacht-cli links DOC

@mentions of other documents in DOC (broken ones marked) and the documents
that mention DOC."),
    (&["path"], "atonacht-cli path DOC|FOLDER [--relative]

Where a document or folder is on disk: the file itself (.xml, .md, a 画板's
.excalidraw, a 数据库's .sqlite; a folder with a 正文: that document's file), or the
folder. --relative: its path from its top-level folder. What Atonacht's
复制路径 and 复制相对路径 copy, and every command takes either back as DOC.

  atonacht-cli path 周报
  atonacht-cli read '/Users/me/Documents/Atonacht Notes/工作/周报.xml'"),
    (&["check"], "atonacht-cli check

The whole library: files that do not parse, mentions of documents that are
gone, empty documents, pictures and files no document uses."),
    (&["new"], "atonacht-cli new TITLE [--in FOLDER | --child-of DOC] [--md TEXT|-] [--kind doc|md|board|table] [--fields A,B,… | --csv TEXT|-] [--open]

--open shows it in Atonacht once written, as 新建 there does (`atonacht-cli open`).
--child-of: 新建子文档, a page under DOC (a Atonacht document), which becomes a
folder holding it, with DOC as the folder's 正文.

A new document (DocxXML; --kind md or --markdown for a .md file), its body
from Markdown; an empty board; or a 数据库 with the columns --fields names,
or from CSV text whose first row names them (types guessed from the values).

  atonacht-cli new 会议纪要 --in 会议 --md '# 议题\\n- [ ] 预算'
  atonacht-cli new 书单 --kind table --fields 书名,作者,状态
  atonacht-cli new 架构图 --kind board"),
    (&["mkdir"], "atonacht-cli mkdir NAME [--in FOLDER]"),
    (&["insert", "add"], "atonacht-cli insert DOC [--after|--before|--into|--end-of REF | --start | --end] --md TEXT|-

New blocks from Markdown; at the end by default. DOC#REF alone means
--after REF. --into puts them inside REF (a list item, quote, callout,
column) after its last child; --end-of at the end of heading REF's section.
A document that is one empty line is replaced. [[path or title]] mentions
another document: in its own top-level folder first, then in the others (several
there: ambiguous; write [[id]]).

  atonacht-cli insert 周报 --after '#3~k7f2' --md '- [ ] 补测试'
  atonacht-cli insert 周报 --after '## 本周进展' --md '- 发布了 0.2.8'
  atonacht-cli insert 方案 --end-of 风险 --md '- 许可证需要审核，见 [[法务/清单]]'"),
    (&["replace"], "atonacht-cli replace DOC#REF [--section] --md TEXT|-

The block (--section: the heading and its section) replaced by the Markdown."),
    (&["delete"], "atonacht-cli delete DOC#REF [--section]"),
    (&["move"], "atonacht-cli move DOC#REF --after|--before|--into|--end-of REF | --start | --end [--section]

  atonacht-cli move 方案#'风险' --section --after '#2~m4qa'"),
    (&["set"], "atonacht-cli set DOC#REF [--text TEXT] [--done|--undone] [--kind text|h1…h9|bullet|ordered|todo|quote|code]
      [--seq-auto|--no-seq-auto] [--align left|center|right] [--bg COLOR] [--color COLOR] [--highlight COLOR]
      [--wrap COLS] [--nowrap COLS]

Changes one block in place: its text (inline Markdown), a todo's state, its
kind, or that a heading numbers itself (--seq-auto, as typing \"1. \" on it
does in the app; --no-seq-auto turns it off; only headings take it); and as
the block menu's 对齐 and 颜色 do, its alignment, its fill (--bg: light-gray …
light-purple, medium-gray, gray, red, orange, yellow, green, blue, purple),
its text's color (--color: gray red orange yellow green blue purple) and
highlight (--highlight, the --bg colors). none clears one. A Markdown page
keeps no numbering, colors or alignment (bad_kind). On a table, --nowrap turns
自动换行 off for columns COLS (numbers from 1: 2,3; or all): their text keeps to
one line, cut with an ellipsis; --wrap turns it back on. Markdown pages keep it.
A block already so fails with no_change.

  atonacht-cli set 发布计划#'#7~p2ka' --done
  atonacht-cli set 周报#'本周进展' --seq-auto
  atonacht-cli set 周报#风险 --bg light-red --color red
  atonacht-cli set 周报#b12 --nowrap 2,3"),
    (&["replace-text", "substitute"], "atonacht-cli replace-text DOC FIND WITH [--regex]

查找和替换 › 全部替换: every hit of FIND in the title and text (any case, as the
find box), replaced, as one change; inline objects are left alone. --regex:
FIND is a regular expression and WITH may use $1, ${name}. Text matches as it
reads: bold, italic, links and inline code need no Markdown, and keep their
style. A FIND with Markdown marks (**粗**) that matches only as text is
replaced so, with a note on stderr. No hit: no_match (exit 3), with the
closest text and its refs, nothing written.

  atonacht-cli replace-text 周报 v1.2 v1.3
  atonacht-cli replace-text 周报 '(\\d+)月' '$1 月' --regex"),
    (&["comments"], "atonacht-cli comments [DOC] [--in FOLDER] [--status open|solved|all] [--all] [--solved]

评论: a page's threads, or (no DOC) those of every page in FOLDER and its
folders, the whole library without one; the open ones unless --status says
otherwise. Each has its id, status, what it is on (anchor: text, block, page,
or deleted when its words are gone — 原文已删除), the words (quote), the blocks
(refs) and every reply. --json for all of it.

  atonacht-cli comments 周报
  atonacht-cli comments --in 项目 --status all --json"),
    (&["comment"], "atonacht-cli comment DOC#REF TEXT [--quote PHRASE [--occurrence N]] [--author NAME]
atonacht-cli comment DOC --page TEXT
atonacht-cli comment reply DOC ID TEXT | edit DOC ID --reply RID TEXT
atonacht-cli comment react DOC ID EMOJI [--reply RID]
atonacht-cli comment solve|reopen DOC ID | delete DOC ID [--reply RID]

A new 评论 on a block: on PHRASE in its words (the Nth time it is there), on
all of them, or on the block itself when it has none (an image, a code block, a
画板); --page: on the whole page (全文评论). TEXT may use Markdown inline
(links, **bold**). The author is --author, else $ATONACHT_AUTHOR, else your
system user's name: an agent writes its own name. `reply` answers a thread,
`edit` changes a reply, `react` gives an emoji on a reply (the first without
--reply; again takes it back), `solve` and `reopen` settle it or open it again,
`delete` removes a reply (the first: the whole thread) or the thread.

  atonacht-cli comment 周报#风险 '这里需要数据支持' --quote 进度落后
  atonacht-cli comment reply 周报 c3k9x2m1q8z0a '已补充' --author Claude
  atonacht-cli comment react 周报 c3k9x2m1q8z0a 👍
  atonacht-cli comment solve 周报 c3k9x2m1q8z0a"),
    (&["tidy-spacing", "spacing"], "atonacht-cli tidy-spacing DOC

整理本文空格: a space between Chinese and Latin letters or digits, everywhere
in the document (title, tables, folded text; not code), as the app's menu does."),
    (&["rename"], "atonacht-cli rename ITEM TITLE

A document or a folder (FOLDER/: a trailing slash says it is the folder). The
file follows the title. Mentions in other documents keep working. A top-level
folder is renamed with `atonacht-cli folders rename`."),
    (&["mv"], "atonacht-cli mv ITEM… FOLDER
atonacht-cli mv ITEM --before ITEM | --after ITEM | --start | --end [--in FOLDER]

Into FOLDER (a full path; a top-level folder's name alone: its top), as a
drag in the sidebar: documents and folders (FOLDER/), several at once in one
commit. Into another top-level folder the files go over and mentions of them
keep working. With a place, ITEM goes among its siblings in the sidebar's
order (`ls --sort place`): before or after one, first, last; --in moves it
there first.

  atonacht-cli mv 工作/周报 工作/旧 工作/草稿/ 归档
  atonacht-cli mv 工作/周报 --before 工作/月报"),
    (&["rm"], "atonacht-cli rm ITEM…

To the trash (a folder with what it holds), kept there as long as `atonacht-cli
settings` says (30 days unless changed); `atonacht-cli untrash` brings it back."),
    (&["table"], "atonacht-cli table DOC[#REF] [--table T] [--view V] [--where 'FIELD OP VALUE']… [--any]
      [--sort FIELD[:desc]]… [--group FIELD]… [--fields A,B] [--limit N] [--offset N]
      [--stats [sum,average…]] [--as json|csv|md]
atonacht-cli table add DOC[#REF] --set Field=Value … | --rows JSON|-
atonacht-cli table update DOC[#REF] ROW --set Field=Value … | --rows JSON|-
atonacht-cli table update DOC --where COND… --set Field=Value …
atonacht-cli table delete DOC[#REF] ROW… | --where COND…
atonacht-cli table duplicate DOC[#REF] ROW… | --where COND…     each copy right below its row
atonacht-cli table move DOC[#REF] ROW… --before ROW | --after ROW | --to N|start|end
atonacht-cli table import DOC (--csv FILE|- | --rows JSON|-) [--create-fields]
atonacht-cli table field add DOC NAME --type T [--options A,B] [--formula EXPR] [--link TABLE [--two-way] [--single]]
      [--lookup LINKFIELD.FIELD [--rollup R]] [--format F] [--after FIELD]
atonacht-cli table field change DOC NAME [--name NEW] [--type T] [--options A,B] [--add-option X] [--remove-option X]
      [--rename-option OLD=NEW] [--formula EXPR] [--link TABLE] [--lookup L.F] [--format F]
atonacht-cli table field rename DOC NAME NEW  |  atonacht-cli table field delete DOC NAME…
atonacht-cli table field duplicate DOC NAME   复制字段: \"NAME 副本\" after it, its cells copied
atonacht-cli table view DOC                   the views and their settings
atonacht-cli table view add DOC NAME [--kind grid|kanban|calendar|gantt|form]
atonacht-cli table view set DOC NAME [--where COND]… [--any] [--sort F[:desc]]… [--group F]… [--hide A,B]
      [--show A,B] [--nowrap A,B] [--wrap A,B] [--order A,B…] [--stack F] [--date F] [--end F] [--stats F=sum,…] [--clear filter|sort|group|stats|hidden]
atonacht-cli table view rename DOC NAME NEW  |  atonacht-cli table view delete DOC NAME
atonacht-cli table new DOC NAME [--fields A,B | --csv FILE|-]   another table in the file
atonacht-cli table rename DOC NAME NEW  |  atonacht-cli table remove DOC NAME [--force]

A 数据库 file, or the 数据库 block REF in a document; --table picks one of
its tables (the first by default). Rows have ids that last (r12).

Reading: every row in the table's order, or with --view a view's 筛选, 排序,
分组 and hidden fields; --where / --sort / --group add to the view (their
sorts and groups come first). OP: = != ~ (contains) !~ > >= < <= empty
notempty before after, or 等于 不等于 包含 不包含 为空 不为空 早于 晚于; only those
the field's type takes (the error lists them). Conditions hold together;
--any: any of the given ones. A date compares with a day (2026-11-26) or one
relative to today: today, yesterday, tomorrow, this_week, last_week,
next_week, this_month, last_month, next_month, past_7, next_7, past_30,
next_30, or any number: past_14 (今天, 本周, 过去 7 天内 …). Grouped output comes in sections (JSON:
groups with field, value, count, rows). --stats gives each column's 统计
(numbers sum/average/min/max, dates earliest/latest, checkboxes
checked/unchecked, the rest filled/unique, or the view's own), or the ones
named. --as csv|md prints the shown rows and fields as CSV or a Markdown
table. The output lists the file's tables and views, and each field's type,
options, formula, link or lookup.

Writing: values are text as the app shows them, written as if pasted:
numbers, dates, checkboxes (true/false), select options (new ones are
added), several joined with commas; a link (关联) takes the other table's
rows by their first field's text, or by id (r12). Computed fields
(formula, lookup, auto_number, created/modified time) cannot be written.
--rows takes [{\"Field\": value}]; for update each needs \"_id\". import
adds rows by column name: a column no field has is an error unless
--create-fields (its type guessed from the values).

Fields: types by key or the app's name (single_select or 单选, link or 关联…):
text single_select multi_select person date attachment number checkbox url
formula lookup auto_number phone email location barcode progress currency
rating link created_time modified_time. A formula is checked before it is
saved (bad_formula, with where). A type change converts the cells and says
how many could not be. --format: plain, thousands, percent, a digit
(decimals), currency=$, stars=N, prefix=X, time, a date format (dash, cn…).
The first field cannot be deleted; the last view and the last table cannot
be removed; a table other tables link to needs --force (those links turn to
text). A view's --nowrap fields keep their text to one line, cut with an
ellipsis, in any row height (自动换行 off; --wrap turns it back on). The subcommand words come first: a document called view, new, field…
is named by its file name (view.sqlite) or path.

  atonacht-cli table 书单 --view 在读 --where '评分 >= 9' --sort 评分:desc
  atonacht-cli table 书单 --where '读完 = this_month' --stats --as md
  atonacht-cli table update 书单 --where '状态 = 想读' --set 状态=在读
  atonacht-cli table field add 书单 作家 --type link --link 作者 --two-way
  atonacht-cli table view set 书单 看板 --group 状态 --hide 备注
  atonacht-cli table view set 书单 表格 --nowrap 简介"),
    (&["board"], "atonacht-cli board DOC[#REF] [--full]
atonacht-cli board add DOC[#REF] --elements JSON|- [--replace]
atonacht-cli board rm DOC[#REF] ID…
atonacht-cli board set DOC ID… [--x N] [--y N] [--stroke #hex] [--fill #hex|none] [--opacity 0-100] [--link URL|none]
atonacht-cli board duplicate|front|back|forward|backward|group|ungroup|lock|unlock DOC ID…
atonacht-cli board align DOC left|right|top|bottom|center|middle ID…
atonacht-cli board distribute DOC x|y ID…  |  atonacht-cli board flip DOC x|y ID…

A 画板 file, or the board block REF in a document. `board` lists elements
(id, type, position, size, text or label, arrow ends) and their bounds;
--full adds the scene as Excalidraw JSON. `board add` takes Excalidraw
element skeletons, as convertToExcalidrawElements does: type (rectangle,
ellipse, diamond, text, arrow, line, frame), x, y, optional width, height,
label: {text}, text (for text), strokeColor, backgroundColor, id (to point
arrows at), start/end: {id} for arrows. New elements go on top; --replace
clears the board first. The rest are the selection's menu: set moves
elements (their labels with them) and colors them; duplicate (the copy
offset, as ⌘D), the layer order, 组合 (an element in a group brings its
group, as a click does), 对齐 (2 or more), 分布 (3 or more), 翻转, 锁定.

  atonacht-cli board add 架构图 --elements '[{\"type\":\"rectangle\",\"id\":\"a\",\"x\":0,\"y\":0,\"label\":{\"text\":\"App\"}},{\"type\":\"rectangle\",\"id\":\"b\",\"x\":300,\"y\":0,\"label\":{\"text\":\"CLI\"}},{\"type\":\"arrow\",\"x\":100,\"y\":35,\"start\":{\"id\":\"a\"},\"end\":{\"id\":\"b\"}}]'"),
    (&["history"], "atonacht-cli history DOC [VERSION]
atonacht-cli history save DOC [--label NAME]
atonacht-cli history label DOC VERSION [NAME]
atonacht-cli history delete DOC VERSION…
atonacht-cli history copy DOC VERSION [TITLE]

The versions kept of DOC, newest first (each save keeps the text it
replaced). With VERSION (its name, or 1 for the newest, 2 …): what changed
from it to now. The rest are 版本历史's buttons: save (保存当前版本, named
or not), label (重命名; no NAME clears it), delete, copy (另存为副本: a new
document from that version, \"<title>（<name or time>）\" by default)."),
    (&["log"], "atonacht-cli log [DOC] [--limit N]

The folder's Git history, newest first: each command or script an agent ran
is one commit, its author the agent (Claude Code, Codex …, 命令行 when the CLI
runs on its own); the user's own editing in Atonacht is \"你\". A folder that is
already a Git repository shows its own commits too. With DOC: only those that
changed it. Needs a history: see `atonacht-cli help git`."),
    (&["revert"], "atonacht-cli revert COMMIT [--take PATH]… [--dry-run]

Undo one commit from `atonacht-cli log` (Atonacht's 撤回这次改动): each file it changed
goes back to how it was before it. A file changed again since is left as it is
and listed, nothing merged: name it with --take to put it back all the same.
The undo is a commit of its own, so it can be undone."),
    (&["git"], "atonacht-cli git [status]
atonacht-cli git on|off [--in FOLDER]
atonacht-cli git always on|off

Whether a folder records its changes in Git, so agents' edits can be seen and
undone (`atonacht-cli log`, `atonacht-cli revert`). on: make the folder a history (in the
folder as .git, or on this computer for a folder iCloud, Dropbox, OneDrive or
Atonacht's sync keeps); off: never record it nor ask again. always on: every
folder an agent edits gets one without asking (Atonacht's 总是初始化). A folder
that is already a Git repository is recorded on refs/atonacht-cli/history/… only:
its branches, index and working tree are left alone. Pictures and files over
20 MB stay out."),
    (&["restore"], "atonacht-cli restore DOC VERSION

DOC put back as it was at VERSION. What it has now is kept as a version
first, so a restore can itself be undone."),
    (&["trash"], "atonacht-cli trash [--in FOLDER]
atonacht-cli trash purge NAME… --force  |  atonacht-cli trash empty --force

What is in the trash (kept 30 days unless `atonacht-cli settings` says otherwise),
with ids for `atonacht-cli untrash`. Each top-level folder has its own; untrash puts
a document back where it was. purge (彻底删除) and empty (清空回收站) delete
for good: they need --force (else error confirm), or --dry-run to see what
would go."),
    (&["untrash"], "atonacht-cli untrash NAME…

Brings the documents and folders called NAME (or with that id) back from the trash, to where they were."),
    (&["import"], "atonacht-cli import PATH… [--in FOLDER]

Copies into the library, the originals left alone: a file — Markdown (.md,
.txt; pictures beside it are copied in), DocxXML (.xml), CSV/TSV (as a
数据库), .excalidraw (as a 画板); a folder of notes (Obsidian, Typora, any
Markdown) as a folder, its sub-folders, front matter and file times kept,
![[embeds]] found as Obsidian finds them, hidden folders and node_modules
skipped."),
    (&["settings"], "atonacht-cli settings [--in FOLDER] [--trash-days N] [--history-limit N]

设置 › 文档库 for each top-level folder (or the one --in names): how many days
the trash keeps things (1–30), how many versions each document keeps (1–30).
Also shows where 快速笔记 go (the app's preference; set it in the app)."),
    (&["assets"], "atonacht-cli assets | atonacht-cli assets clean [NAME…]

清理未使用的图片和附件: the files in .assets no document uses, with sizes;
clean moves them (or the ones named) out, as the app does."),
    (&["info"], "atonacht-cli info ITEM

文档信息: path, id, kind, top-level folder, created and modified, pinned, the
file on disk; created as the row under the app's title says it (a date in the
front matter, created or date, first); for a document 字数 and 字符数 (as the app counts), bytes, versions
kept and rev; for a folder how many documents and folders it holds."),
    (&["props"], "atonacht-cli props DOC [--icon EMOJI|none] [--cover FILE|none] [--cover-x N] [--cover-y N]
      [--width standard|wide|full] [--reading on|off] [--refs on|off] [--outline on|off]
      [--info-row off|created,modified]
      [--set KEY=VALUE]… [--type KEY=text|list|number|checkbox|date|datetime]…
      [--add KEY=ITEM]… [--remove KEY=ITEM]… [--rename OLD=NEW]… [--unset KEY]…
      [--yaml TEXT]

A document's own settings, shown, or set: 文档图标, 封面 (a picture copied
in; -1…1 places it), 页宽, 阅读模式, 显示引用列表, the pinned 目录, the
文档信息 row under the title. Icon and cover are a Atonacht document's.

  atonacht-cli props 周报 --icon 📝 --width wide"),
    (&["export"], "atonacht-cli export DOC --to FILE.md [--all] [--force]
atonacht-cli export BOARD --to FILE.svg|FILE.excalidraw

下载为 → Markdown: 仅文本, or with --all 所有内容 (pictures, files and each
画板's SVG and .excalidraw in assets/ beside it). A 画板 exports as SVG or
Excalidraw. An existing file needs --force. PDF and printing need the app; a
数据库 exports with `atonacht-cli table DOC --as csv`."),
    (&["window", "windows"], "atonacht-cli window front | fullscreen [--exit] | center [--screen N] | size WxH
atonacht-cli window move X,Y [--screen N] | maximize | minimize | status [--json]

Atonacht's window, as the user would arrange it. `front` brings Atonacht forward
without changing what it shows, starting it when it isn't running; every other
command needs it running (not_running, exit 1). The rest act on the front
window, or the one --window names: its number in `status` (1 is the front
one), its id, or words of its title.
`size` and `move` are in points (what the system's display settings call the
screen's size), `move` from the top-left of the window's screen, or of screen
N (1 the main one; `status` lists them). `center` uses the screen's free part,
without the menu bar and Dock. `fullscreen --exit` leaves full screen; size,
move and center ask for that first (bad_state). Each prints the window as it
is afterwards, as `status` does: number (* in front), size, place, screen,
fullscreen or maximized, title. On Wayland an app may not place its windows:
move and center fail with unsupported. --dry-run prints the request only.
This talks to the running app over a channel of its own that only your user
can open; a web page's `atonacht://` link can't move windows.

  atonacht-cli window front
  atonacht-cli window size 1280x800 && atonacht-cli window center
  atonacht-cli window move 0,0 --screen 2
  atonacht-cli window status --json"),
    (&["batch"], "atonacht-cli batch [JSON|-]

A JSON list of operations, [{\"op\": NAME, \"args\": {…}}, …] (the names
`atonacht-cli call` takes), from the argument or stdin, run in order as one
commit: if one fails, nothing is written. The output has each one's result
under results, and what was written under changes.

  echo '[{\"op\":\"mkdir\",\"args\":{\"name\":\"归档\"}},{\"op\":\"mv\",\"args\":{\"doc\":\"周报\",\"folder\":\"归档\"}}]' | atonacht-cli batch"),
    (&["run"], "atonacht-cli run [FILE|-] [-e CODE] [--timeout SECS] [--dry-run]

A JavaScript script against `lib` (see `atonacht-cli guide`, \"Script API\"). The
whole script is one transaction: if it throws or times out (60 s), nothing
is written. Top-level await and return work; a returned value is printed.

  atonacht-cli run -e 'return lib.find(\"预算\").results.map(r => r.path)'"),
    (&["call"], "atonacht-cli call OP [JSON|-]

Any operation by its name with JSON arguments, as `lib.call` in a script.
Operations: ls find load outline read blocks links check history trash_list
info props settings assets (reading; props and settings also write);
insert replace remove move set create mkdir rename mv trash pin unpin lock unlock
duplicate restore untrash import replace_text tidy_spacing
comments comment_add comment_reply comment_edit comment_react comment_solve
comment_reopen comment_delete
trash_purge version_save version_label version_delete version_copy
assets_clean table table_add table_update table_delete table_duplicate
table_move table_import table_field_add table_field_change
table_field_duplicate table_field_delete table_views table_view_add
table_view_set table_view_rename table_view_delete table_new table_rename
table_remove board board_add board_remove board_set board_act; export
(shell only). Arguments are the commands' options by name, the
document as \"doc\" and a block as \"at\". `load` is what lib.doc does:
a document's path, title and rev loaded into the script (not shown in the
app; that is `atonacht-cli open`).

  atonacht-cli call blocks '{\"doc\": \"周报\", \"kind\": \"todo\", \"done\": false}'"),
    (&["mcp"], "atonacht-cli mcp [--library DIR]

An MCP server on stdin/stdout with two tools: `atonacht-cli` (a command line) and
`atonacht_run` (a script). For agents that speak MCP but have no shell. E.g. in
an MCP client's settings: {\"command\": \"atonacht-cli\", \"args\": [\"mcp\"]}"),
    (&["folders"], "atonacht-cli folders [ls] | atonacht-cli folders add PATH [--force] | atonacht-cli folders remove NAME|PATH|KEY
atonacht-cli folders rename NAME|PATH|KEY NEW | atonacht-cli folders order NAME|KEY…

The top-level folders Atonacht's sidebar lists on this computer (主页), as
添加文件夹 / 从侧栏移除 in the app keep them: each line is name, path on disk,
key, and `default` for the one new things go to. `add` opens a folder where it
is (nothing is copied; a hidden .atonacht-cli folder is made in it); it must exist,
not be open already, not be inside one that is open, not hold one, and not be
a disk's top, the home folder or a system folder. A folder with a great many
files (dependencies and build output not counted) asks first, as the app does:
--force adds it anyway.
`remove` takes it off the sidebar; its files stay as they are. `rename`
renames the folder on disk (重命名); `order` puts the ones named first, in
that order, as a drag in the sidebar. A running
Atonacht shows the change within a few seconds. --dry-run checks, writes nothing.

  atonacht-cli folders add ~/Documents/Notes
  atonacht-cli folders remove Notes"),
    (&["open"], "atonacht-cli open DOC[#REF] [--dry-run] | atonacht-cli open --folder FOLDER | atonacht-cli open --trash

Shows the document in Atonacht, scrolled to the block REF names and with that
block selected (REF as `atonacht-cli read` takes it: #3~k7f2, #2.1 or a heading's
text), a folder's page (a top-level folder's name opens its own), or the
trash (after `atonacht-cli rm`, say). `atonacht-cli new … --open` opens what it made. Atonacht
is launched if it isn't running. It goes through a atonacht:// link, which only
navigates: it prints the link; --dry-run prints it without opening it. The
link goes to the installed Atonacht (a development preview does not take them). With
--library DIR, that folder must be open in Atonacht (`atonacht-cli folders add`).

  atonacht-cli open 工作/周报#风险
  atonacht-cli open --folder 工作/项目"),
    (&["duplicate", "cp"], "atonacht-cli duplicate ITEM [TITLE]

创建副本: a copy of the document (a 画板, a 数据库, a folder's 正文 too) or
the folder (FOLDER/, with all it holds) beside it, titled TITLE or \"<title> 副本\" as the app names it. Links inside the
copy still point where they pointed.

  atonacht-cli duplicate 工作/周报 \"周报 模板\""),
    (&["pin", "unpin"], "atonacht-cli pin ITEM… | atonacht-cli unpin ITEM…

添加到「置顶」/ 从「置顶」移除: the document or folder shows in the sidebar's 置顶
list (`ls --json` says `pinned`). The file itself is not touched.

  atonacht-cli pin 工作/周报"),
    (&["lock", "unlock"], "atonacht-cli lock ITEM… | atonacht-cli unlock ITEM…

Lock / unlock: a locked document is not edited, renamed, moved or put in the trash
(by Atonacht, atonacht-cli or an agent) until it is unlocked; writes fail with `locked`.
A locked folder (FOLDER/, a top-level one too) holds everything in it, what goes
in later too, and takes nothing new. The lock syncs; its files are marked
read-only (macOS: locked) for other programs. `ls --json` says `locked`.

  atonacht-cli lock 工作/合同
  atonacht-cli unlock 工作/"),
    (&["guide", "skill"], "atonacht-cli guide
atonacht-cli guide import [--in FOLDER] [--lang zh|en|ko]

The full guide for agents: addressing, every command, the script API,
examples. It matches this atonacht-cli; the agent skill (npx skills add
pham-noah/atonacht-revival) carries the same guide as its reference.

`guide import` is Settings › About › Import the latest guide (设置 › 关于 ›
导入最新的开始指南): the Getting started guide (开始指南) that comes with this
version, as a new folder at the top of a top-level folder: \"Atonacht Guide\",
or \"Atonacht 指南\" in Chinese, numbered when the name is taken. Nothing there
is overwritten; pictures the library already has under another file of the
same name go to .assets/guides-2/ (and so on). --in picks the top-level folder
(default: the one Atonacht first put the guide in, else the first); --lang
the guide's language (default: Atonacht's saved language, Korean for ko, Chinese for 简体中文, else English).

  atonacht-cli guide import --in \"Atonacht Notes\" --lang en"),
];

pub fn of(cmd: Option<&str>) -> R<String> {
    let Some(c) = cmd else {
        return Ok(format!("{HELP}\n"));
    };
    COMMANDS
        .iter()
        .find(|(names, _)| names.contains(&c))
        .map(|(_, t)| format!("{t}\n"))
        .ok_or_else(|| {
            fail("usage", format!("no command {c:?}")).hint("`atonacht-cli help` lists them")
        })
}
