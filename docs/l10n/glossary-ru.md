# Russian (ru) glossary

Reference for translating Atonacht's interface into Russian (`src/l10n/ru.rs`). New strings follow this table. Sources, in order of priority: the Russian macOS system UI (menus *Файл / Правка / Формат / Вид / Окно / Справка*, Finder, *Корзина*, *Настройки*), then Notion, Obsidian and Lark in Russian, then Microsoft Word / Windows for Windows-only strings (*Проводник*, *область уведомлений*). The board (Excalidraw-based) strings follow Excalidraw's Russian wording where it does not clash with the terms below.

## Conventions

| Topic | Rule |
|---|---|
| Person | **вы**, lowercase: *Введите заголовок*, *Повторите попытку*. Never *ты* (one exception: the sentence the user pastes to their agent, `按照 {} 安装…`, speaks to the agent: *Установи…*). Avoid gendered agreement with the user (*Удалить навсегда?*, not *Вы уверены, что…*; *Вход выполнен*). |
| Mood | Buttons and menu items: perfective infinitive or noun (*Сохранить*, *Переместить в Корзину*, *Режим чтения*). Settings that stay on: noun or imperfective infinitive (*Переносить строки*). Instructions and placeholders: imperative (*Введите…*, *Перетащите…*). Setting descriptions: third person present (*Показывает заголовки сбоку от текста.*). |
| Capitalization | Sentence case: capital on the first word only (*Новое окно заметки*). *Корзина* keeps its capital everywhere, as in macOS. Weekdays, months in dates and Vim mode names are lowercase; the standalone month list and the calendar's column heads are capitalized. |
| ё | Always written: *Подчёркнутый*, *Ещё*, *Чёрный*. |
| Quotation marks | « » without inner spaces, for names and quoted UI labels: *Убрать «{}» из боковой панели?*. Menu paths quote each label: *«Настройки» › «Правка»*. |
| Dash | Em dash with spaces ( — ); no hyphen in its place. Ranges take an en dash without spaces (*1–30*). |
| Ellipsis | Single character … wherever the source has … or `...` in prose. |
| Failure messages | *Не удалось + infinitive* (*Не удалось сохранить: {}*). |
| Success toasts | Short participle in the neuter (*Перемещено*, *Восстановлено*) or agreeing with a noun (*Ссылка скопирована*). No full stop on short toasts. |
| Names in a sentence | A document or folder name cannot be declined and has no known gender: put it after a colon or a noun (*Изменено: «{}»*, *в папке «{}»*), not as the subject of a past-tense verb. |
| Plurals | `{n|one:# …|few:# …|many:# …|other:# …}` (or `{|one:…}` for an unnamed `{}`), always with all four forms. CLDR: `one` 1, 21, 31…; `few` 2–4, 22–24…; `many` 0, 5–20, 25…; `other` fractions, which take the genitive singular (*1,5 дня*). Where the case is not the nominative, all forms follow it (*в # документе / документах*). A count at the end after a colon needs no plural (*Удалено: {}*). |
| Numbers / units | Plain space before %: *{} %*, but *100% ширины страницы* in the fixed width presets. МБ. Countdown units: *д / ч / мин / с*. Relative time in full words: *5 минут назад*, *только что*. |
| Dates | Day before month with dots: `{d}.{mo}.{y}`, `{d}.{mo}`. A month in words is in the genitive after a day (*8 марта*), in the nominative on its own (*Март*). Weekdays short *пн вт ср чт пт сб вс*. |
| Keys | *Enter*, *Esc*, *Backspace*, *Tab* stay in Latin; *Пробел* is translated. Keep ⌘⇧⌥⌃ and *Ctrl+Shift+M* exactly as in the source. |
| Product | **Atonacht** is not declined (*документ Atonacht*, *после выхода из Atonacht*). `atonacht-cli`, `.atonacht`, `.gitignore`, `.assets`, `.base`, Markdown, DocxXML, CSV, YAML, PATH, iCloud Drive, Git, Feishu, Obsidian stay as is. *Приложение* for "app". |
| Length | Menu items and buttons stay short; Russian runs longer than English, so prefer the noun or drop a word the context already gives. |

## macOS menus and system terms

| 中文 | English | Русский |
|---|---|---|
| 关于 Atonacht | About Atonacht | О программе Atonacht |
| 设置 / 设置… | Settings | Настройки / Настройки… |
| 服务 / 隐藏 Atonacht / 隐藏其他 / 全部显示 | Services / Hide / Hide Others / Show All | Службы / Скрыть Atonacht / Скрыть остальные / Показать все |
| 退出 Atonacht | Quit Atonacht | Завершить Atonacht |
| 文件 / 编辑 / 插入 / 格式 | File / Edit / Insert / Format | Файл / Правка / Вставка / Формат |
| 视图 / 前往 / 窗口 / 帮助 | View / Go / Window / Help | Вид / Переход / Окно / Справка |
| 撤销 / 重做 | Undo / Redo | Отменить / Повторить |
| 取消 | Cancel | Отмена |
| 剪切 / 拷贝·复制 / 粘贴 / 全选 | Cut / Copy / Paste / Select All | Вырезать / Скопировать / Вставить / Выбрать все |
| 最小化 / 缩放 / 最大化 / 还原 | Minimize / Zoom / Maximize / Restore | Свернуть / Изменить масштаб / Развернуть / Восстановить |
| 进入 / 退出全屏 | Enter / Exit Full Screen | Вкл. / выкл. полноэкранный режим |
| 放大 / 缩小 / 实际大小 | Zoom In / Out / Actual Size | Увеличить / Уменьшить / Фактический размер |
| 访达 / 文件资源管理器 / 文件管理器 | Finder / File Explorer / file manager | Finder / Проводник / файловый менеджер (в меню: *Показать в папке*) |
| 剪贴板 | clipboard | буфер обмена |
| 系统托盘 | system tray | область уведомлений |
| 应用程序（文件夹） | Applications | Программы |
| 确定 / 确认 | OK / Confirm | ОК / Подтвердить |
| 输入法 | input method | раскладка |

## Core concepts

| 中文 | English | Русский | Note |
|---|---|---|---|
| 文档 | document | документ | |
| 笔记 | note | заметка | Quick-note window, database note column and general copy about the app. |
| 快速笔记 | quick note | быстрая заметка | |
| 日记 | daily note | заметка дня | Not *дневник*. |
| 文件夹 / 子文件夹 | folder / subfolder | папка / вложенная папка | |
| 文档库 | library | библиотека | The board's shape library (素材库) is also *библиотека*. |
| 真实文件夹 | real folders | обычные папки | |
| 我的文档 | My documents | Мои документы | |
| 数据库 | database | база данных | |
| 多维表格 | Base | Base | Lark product name. |
| 画板 / 画布 | board / canvas | доска / холст | |
| 表格 | table | таблица | |
| 置顶 / 取消置顶 | pin / unpin | закрепить / открепить; section *Закреплённые* | 置顶 is one key for the section and the menu item. |
| 收藏 | favorites | избранное | |
| 回收站 | Trash | Корзина | *Переместить в Корзину*, *Очистить Корзину*. |
| 彻底删除 | delete permanently | удалить навсегда | |
| 快捷键 | keyboard shortcut | сочетание клавиш / сочетание | Not *горячие клавиши*. |
| 侧栏 | sidebar | боковая панель | |
| 目录 / 文档大纲 | outline | оглавление | |
| 标题 | heading / title | заголовок | *Заголовок 1…9* for heading levels. |
| 正文 | body text | текст | |
| 块 | block | блок | |
| 高亮块 | callout | выноска | |
| 分栏 | columns (layout) | колонки | Table columns are *столбцы*. |
| 子文档 | child page | вложенный документ | |
| 标签 | tag | тег | A tab is *вкладка*. |
| 提及 | mention | упоминание | |
| 日期提醒 / 倒计时 | date reminder / countdown | напоминание о дате / обратный отсчёт | |
| 公式 | equation / formula | формула | |
| 模板 / 主题 | template / theme | шаблон / тема | |
| 副本 / 创建副本 | copy / duplicate | копия / дублировать | |
| 版本历史 / 命名版本 | version history / named version | история версий / именованная версия | |
| 反向引用 / 引用列表 | backlinks / references | обратные ссылки / список ссылок | |
| 资源 / 附件 | assets / attachment | ресурсы / вложение | |
| 阅读模式 / 编辑模式 | reading / edit mode | режим чтения / режим правки | |
| 专注模式 / 打字机模式 / 段落聚焦 | Focus mode / Typewriter / Paragraph focus | режим фокусировки / режим пишущей машинки / фокус на абзаце | |
| 单独打开的文件 | file opened on its own | файл, открытый отдельно | |
| 头像 | avatar | аватар | |
| 命令行工具 | command line tool | инструмент командной строки | |
| Agent / Skill | agent / skill | агент / навык | |

## Editing and formatting

| 中文 | English | Русский |
|---|---|---|
| 加粗·粗体 / 斜体 / 下划线 / 删除线 | Bold / Italic / Underline / Strikethrough | Полужирный / Курсив / Подчёркнутый / Зачёркнутый |
| 行内代码 / 代码块 | Inline code / Code block | Код в строке / Блок кода |
| 无序列表 / 有序列表 / 任务列表 | Bulleted / Numbered / To-do list | Маркированный список / Нумерованный список / Список задач |
| 引用 / 分割线 | Quote / Divider | Цитата / Разделитель |
| 链接 / 编辑链接 / 移除链接 | Link | Ссылка / Изменить ссылку / Удалить ссылку |
| 文字颜色 / 背景颜色 | Text / Background color | Цвет текста / Цвет фона |
| 增加·减少缩进 | Indent / Outdent | Увеличить·Уменьшить отступ |
| 自动换行 | Wrap lines | Переносить строки |
| 清除格式 | Clear formatting | Очистить форматирование |
| 转换为 | Turn into | Преобразовать в |
| 查找 / 替换 / 全部替换 | Find / Replace / Replace all | Найти / Заменить / Заменить все |
| 区分大小写 / 全词匹配 / 正则表达式 | Match case / Whole word / Regex | Учитывать регистр / Слово целиком / Регулярное выражение |
| 描述（图片、表格） | caption | подпись |
| 裁剪 | crop | обрезать |
| 封面 / 图标 | cover / icon | обложка / значок |
| 粘贴为纯文本 | Paste as plain text | Вставить как обычный текст |
| 复制为 Markdown | Copy as Markdown | Скопировать как Markdown |
| 复制为 Markdown 表格 | Copy as Markdown table | Скопировать в Markdown |
| 中英文之间自动加空格 | spacing between Chinese and English | пробел между китайским и английским |
| 拼写检查 / 语法 | spelling / grammar | проверка правописания / грамматика |
| 斜杠菜单 | slash menu | меню «/» |

## Database

| 中文 | English | Русский |
|---|---|---|
| 字段 / 记录 / 视图 / 选项 | field / record / view / option | поле / запись / представление / вариант |
| 筛选 / 排序 / 分组 / 填色 | filter / sort / group / color | фильтр / сортировка / группировка / цвет |
| 表格视图 / 看板 / 日历 / 甘特 / 表单 | grid / kanban / calendar / Gantt / form | таблица / канбан / календарь / диаграмма Ганта / форма |
| 单选 / 多选 / 复选框 | single / multiple select / checkbox | один вариант / несколько вариантов / флажок |
| 关联 / 双向关联 / 查找引用 | link / two-way link / lookup | связь / двусторонняя связь / подстановка |
| 人员 / 附件 / 评分 / 进度 / 货币 | person / attachment / rating / progress / currency | человек / вложение / оценка / прогресс / валюта |
| 自动编号 / 创建于 / 最后更新于 | auto number / created / last modified | автономер / создано / последнее изменение |
| 冻结 | freeze | закрепить |
| 统计 / 求和 / 平均值 / 计数 | summary / sum / average / count | итоги / сумма / среднее / количество |
| 符合以下 所有 / 任一 条件 | match all / any | Выполнены условия: все / любое |
| 等于 / 包含 / 为空 | is / contains / is empty | равно / содержит / пусто |

## Board (whiteboard)

| 中文 | English | Русский |
|---|---|---|
| 套索选择 / 抓手 / 框选 | Lasso / Hand / Box select | Лассо / Рука / Выбор рамкой |
| 矩形 / 菱形 / 椭圆 / 箭头 / 线条 | shapes | Прямоугольник / Ромб / Эллипс / Стрелка / Линия |
| 拐角箭头 / 曲线箭头 | elbow / curved arrow | Ломаная стрелка / Изогнутая стрелка |
| 自由书写 / 橡皮 / 便签 / 画框 | Draw / Eraser / Sticky note / Frame | Рисование / Ластик / Стикер / Фрейм |
| 描边 / 填充 / 透明度 | stroke / fill / opacity | обводка / заливка / непрозрачность |
| 置于顶层·底层 / 上移·下移一层 | bring to front / back | На передний·задний план / На уровень вперёд·назад |
| 编组 / 解除编组 / 锁定 / 解锁 | group / ungroup / lock / unlock | Сгруппировать / Разгруппировать / Заблокировать / Разблокировать |
| 吸附 | snap | привязка |
| 手写（字体） | hand-drawn | от руки; *рукописный шрифт* for the CJK handwriting font |
| 流程图 | flowchart | блок-схема |

## Vim

| 中文 | English | Русский |
|---|---|---|
| Vim 编辑模式 | Vim mode | Режим Vim |
| 普通 / 插入 / 可视 模式 | Normal / Insert / Visual | обычный режим / режим вставки / визуальный режим |
| 整行可视 | Visual line | визуальный построчный |
| 光标 | caret | курсор |
| 删除 / 修改 / 复制 (yank) / 粘贴 | d / c / y / p | Удалить / Изменить / Скопировать / Вставить |
| 文本对象 / 内部 / 连同边界 | text object / inner / around | Текстовый объект / Внутри / С границами |
| Flash 跳转 / 标签 | Flash jump / label | Переход Flash / метка |
| 词 / 词首 / 词尾 | word | слово / начало слова / конец слова |

## Updates, sync, import / export

| 中文 | English | Русский |
|---|---|---|
| 检查更新… / 自动检查更新 | Check for Updates… | Проверить обновления… / Проверять обновления автоматически |
| 已是最新版本 | up to date | Установлена последняя версия |
| 重启以更新 | Restart to Update | Перезапустить и обновить |
| 下载更新 / 新版本 | download | Загрузить / новая версия |
| 下载 (вложения, изображения) | download a file | Скачать |
| 回滚 | roll back | вернуться к версии; откатить |
| 同步 / 立即同步 | sync / sync now | синхронизация / Синхронизировать |
| 导入 / 导出 | import / export | импортировать / экспортировать; nouns *импорт*, *экспорт* |
| 导入中断 / 导入失败 | import stopped / failed | Импорт прерван / Не удалось импортировать |
| 原文件保持原样 | originals untouched | исходные файлы не меняются |
| 改为真实文件夹 | move to real folders | перейти на обычные папки |
