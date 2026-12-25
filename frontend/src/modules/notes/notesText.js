// 笔记模块内文案：zh / en 成对维护，tt() 跟随全局 locale 响应式切换。
import { locale } from '../../utils/i18n'

const D = {
  // 标题与通用
  'notes.title': ['笔记', 'Notes'],
  'notes.quickActions': ['快捷操作', 'Quick actions'],
  'notes.newNote': ['新建笔记', 'New note'],
  'notes.untitled': ['无标题', 'Untitled'],
  'notes.noContent': ['暂无正文', 'No content'],
  'notes.allNotes': ['全部笔记', 'All notes'],
  'notes.starred': ['收藏', 'Favorites'],
  'notes.trash': ['回收站', 'Trash'],
  'notes.notebooks': ['笔记本', 'Notebooks'],
  'notes.tags': ['标签', 'Tags'],
  'notes.newNotebook': ['新建笔记本', 'New notebook'],
  'notes.newTag': ['新建标签', 'New tag'],
  'notes.renameNotebook': ['重命名笔记本', 'Rename notebook'],
  'notes.renameTag': ['重命名标签', 'Rename tag'],
  'notes.notebookName': ['笔记本名称', 'Notebook name'],
  'notes.tagName': ['标签名称', 'Tag name'],
  'notes.notebookColor': ['颜色', 'Color'],
  'notes.namePh': ['输入名称…', 'Enter a name…'],
  'notes.nameRequired': ['名称不能为空', 'Name is required'],
  'notes.nameTooLong': ['名称不能超过 40 个字符', 'Name must be at most 40 characters'],
  'notes.notebookExists': ['已存在同名笔记本', 'A notebook with this name already exists'],
  'notes.tagExists': ['已存在同名标签', 'A tag with this name already exists'],
  'notes.rename': ['重命名', 'Rename'],
  'notes.delete': ['删除', 'Delete'],
  'notes.confirm': ['确定', 'OK'],
  'notes.cancel': ['取消', 'Cancel'],
  'notes.confirmTitle': ['确认操作', 'Confirm'],
  'notes.notebookCreated': ['已创建笔记本「{name}」', 'Notebook "{name}" created'],
  'notes.notebookRenamed': ['已重命名为「{name}」', 'Renamed to "{name}"'],
  'notes.notebookDeleted': ['已删除笔记本「{name}」', 'Notebook "{name}" deleted'],
  'notes.tagCreated': ['已创建标签「{name}」', 'Tag "{name}" created'],
  'notes.tagRenamed': ['已重命名为「{name}」', 'Renamed to "{name}"'],
  'notes.tagDeleted': ['已删除标签「{name}」', 'Tag "{name}" deleted'],
  'notes.deleteNotebookConfirm': ['删除笔记本「{name}」？其中的笔记会移到「{fallback}」，不会被删除。', 'Delete notebook "{name}"? Its notes will be moved to "{fallback}" — nothing will be deleted.'],
  'notes.deleteTagConfirm': ['删除标签「{name}」？该标签会从所有笔记上移除。', 'Delete tag "{name}"? It will be removed from all notes.'],
  'notes.deleteNotebookAction': ['删除笔记本', 'Delete notebook'],
  'notes.deleteTagAction': ['删除标签', 'Delete tag'],

  // 侧栏底部导入导出
  'notes.import': ['导入', 'Import'],
  'notes.export': ['导出', 'Export'],
  'notes.exportAllJson': ['导出全部笔记（JSON 备份）', 'Export all notes (JSON backup)'],
  'notes.importJson': ['导入 JSON 备份', 'Import JSON backup'],
  'notes.importMd': ['导入 Markdown 文件', 'Import Markdown file'],
  'notes.exportDone': ['已导出', 'Exported'],
  'notes.exportFailed': ['导出失败：{detail}', 'Export failed: {detail}'],
  'notes.copied': ['已复制 Markdown', 'Markdown copied'],
  'notes.copyFailed': ['复制失败，请手动选择文本复制', 'Copy failed — please select and copy manually'],
  'notes.clearSearch': ['清除搜索', 'Clear search'],
  'notes.importDone': ['已导入 {notes} 条笔记、{notebooks} 个笔记本、{tags} 个标签', 'Imported {notes} notes, {notebooks} notebooks, {tags} tags'],
  'notes.importFailed': ['导入失败：{detail}', 'Import failed: {detail}'],
  'notes.importEmpty': ['文件中没有可导入的笔记', 'No importable notes found in the file'],
  'notes.importMdDone': ['已导入笔记「{title}」', 'Imported note "{title}"'],
  'notes.importReadFailed': ['读取文件失败：{detail}', 'Failed to read file: {detail}'],
  'notes.defaultNotebook': ['我的笔记', 'My Notes'],
  'notes.ideasNotebook': ['灵感收集', 'Ideas'],

  // 列表区
  'notes.searchPlaceholder': ['搜索标题、正文、标签…', 'Search titles, content, tags…'],
  'notes.sort': ['排序', 'Sort'],
  'notes.sortUpdatedDesc': ['最近更新', 'Recently updated'],
  'notes.sortUpdatedAsc': ['最早更新', 'Least recently updated'],
  'notes.sortCreatedDesc': ['最近创建', 'Recently created'],
  'notes.sortTitle': ['按标题', 'By title'],
  'notes.count': ['{n} 条笔记', '{n} notes'],
  'notes.trashCount': ['{n} 条', '{n} items'],
  'notes.noNotes': ['还没有笔记', 'No notes yet'],
  'notes.noNotesHint': ['点击「新建笔记」开始记录想法，支持 Markdown、图片和标签。', 'Click "New note" to start writing — Markdown, images and tags are supported.'],
  'notes.noMatch': ['没有找到匹配的笔记', 'No matching notes'],
  'notes.noMatchHint': ['换个关键词，或清除筛选条件再试试。', 'Try another keyword or clear the filter.'],
  'notes.trashEmpty': ['回收站是空的', 'Trash is empty'],
  'notes.trashEmptyHint': ['删除的笔记会先放到这里，可随时还原。', 'Deleted notes land here and can be restored anytime.'],
  'notes.noNotebookNotes': ['这个笔记本还没有笔记', 'No notes in this notebook'],
  'notes.noNotebookNotesHint': ['点击「新建笔记」会在当前笔记本中创建一条新笔记。', 'Click "New note" to create one in this notebook.'],
  'notes.noTagNotes': ['这个标签下还没有笔记', 'No notes with this tag'],
  'notes.noTagNotesHint': ['新建笔记或在笔记中添加该标签即可看到。', 'Create a note or add this tag to a note to see it here.'],
  'notes.noStarNotes': ['还没有收藏的笔记', 'No favorites yet'],
  'notes.noStarNotesHint': ['点击笔记上的星标，将重要的内容收藏到这里。', 'Star a note to keep it handy here.'],
  'notes.trashHint': ['已删除的笔记会保留在这里，直到你彻底删除或清空回收站。', 'Deleted notes stay here until you delete them permanently or empty the trash.'],

  // 卡片操作
  'notes.actions.star': ['收藏', 'Add to favorites'],
  'notes.actions.unstar': ['取消收藏', 'Remove from favorites'],
  'notes.actions.pin': ['置顶', 'Pin to top'],
  'notes.actions.unpin': ['取消置顶', 'Unpin'],
  'notes.actions.restore': ['还原', 'Restore'],
  'notes.actions.deleteForever': ['彻底删除', 'Delete permanently'],
  'notes.actions.trash': ['移入回收站', 'Move to trash'],
  'notes.actions.duplicate': ['创建副本', 'Duplicate note'],
  'notes.actions.copyMd': ['复制 Markdown', 'Copy Markdown'],
  'notes.actions.exportMd': ['导出 Markdown', 'Export Markdown'],
  'notes.actions.exportHtml': ['导出 HTML', 'Export HTML'],
  'notes.actions.exportTxt': ['导出纯文本', 'Export plain text'],
  'notes.actions.more': ['更多操作', 'More actions'],
  'notes.trashDone': ['已移入回收站', 'Moved to trash'],
  'notes.restoreDone': ['已还原笔记', 'Note restored'],
  'notes.deleteForeverDone': ['已彻底删除笔记', 'Note permanently deleted'],
  'notes.duplicateDone': ['已创建笔记副本', 'Note duplicated'],
  'notes.duplicatedSuffix': ['副本', 'copy'],
  'notes.reduceTitle': ['已移入回收站', 'Moved to trash'],

  // 回收站
  'notes.emptyTrash': ['清空回收站', 'Empty trash'],
  'notes.emptyTrashConfirm': ['确定清空回收站？其中的 {n} 条笔记将被彻底删除，无法恢复。', 'Empty the trash? {n} notes will be permanently deleted and cannot be recovered.'],
  'notes.emptyTrashDone': ['回收站已清空', 'Trash emptied'],
  'notes.deleteForeverConfirm': ['彻底删除「{title}」？此操作无法恢复。', 'Permanently delete "{title}"? This cannot be undone.'],

  // 编辑器头部
  'notes.editor.titlePh': ['输入笔记标题…', 'Note title…'],
  'notes.editor.notebook': ['笔记本', 'Notebook'],
  'notes.editor.addTag': ['添加标签', 'Add tag'],
  'notes.editor.removeTag': ['移除标签', 'Remove tag'],
  'notes.editor.tagInputPh': ['搜索或新建标签…', 'Search or create a tag…'],
  'notes.editor.tagPickerEmpty': ['还没有标签，输入名称后回车创建', 'No tags yet — type a name and press Enter'],
  'notes.editor.createTag': ['创建标签「{name}」', 'Create tag "{name}"'],
  'notes.editor.words': ['{n} 字', '{n} words'],
  'notes.editor.chars': ['{n} 字符', '{n} chars'],
  'notes.editor.lines': ['{n} 行', '{n} lines'],
  'notes.editor.saved': ['已保存', 'Saved'],
  'notes.editor.saving': ['保存中…', 'Saving…'],
  'notes.editor.saveError': ['保存失败', 'Save failed'],
  'notes.editor.saveFailedTip': ['本地存储空间不足或不可用，最近的修改可能未保存', 'Local storage is full or unavailable — recent changes may not be saved'],
  'notes.editor.created': ['创建于 {time}', 'Created {time}'],
  'notes.editor.updated': ['更新于 {time}', 'Updated {time}'],
  'notes.editor.trashedHint': ['这条笔记在回收站中，还原后可继续编辑', 'This note is in the trash. Restore it to keep editing.'],
  'notes.editor.restore': ['还原', 'Restore'],
  'notes.editor.modeEdit': ['编辑', 'Edit'],
  'notes.editor.modeSplit': ['分栏', 'Split'],
  'notes.editor.modePreview': ['预览', 'Preview'],
  'notes.editor.placeholder': ['开始用 Markdown 记录…', 'Start writing in Markdown…'],
  'notes.editor.noPreview': ['还没有内容，写点什么再预览吧。', 'Nothing to preview yet — start writing.'],
  'notes.editor.autosaveHint': ['修改会自动保存到本地', 'Changes are saved locally as you type'],
  'notes.savedToast': ['已保存', 'Saved'],

  // 空编辑器
  'notes.empty.title': ['选择或新建一条笔记', 'Select or create a note'],
  'notes.empty.desc': ['在左侧选择一条笔记开始编辑，或新建一条笔记记录你的想法。所有内容都保存在本地数据目录中，重启或换端口都不会丢。', 'Pick a note on the left to start editing, or create a new one. Everything is stored in your local data directory and survives restarts.'],
  'notes.empty.shortcuts': ['快捷键', 'Shortcuts'],
  'notes.empty.scNew': ['新建笔记', 'New note'],
  'notes.empty.scSearch': ['搜索笔记', 'Search notes'],
  'notes.empty.scSave': ['立即保存', 'Save now'],
  'notes.empty.scBold': ['加粗选中文本', 'Bold selection'],
  'notes.empty.scLink': ['插入链接', 'Insert link'],

  // 工具栏
  'notes.toolbar.h1': ['一级标题', 'Heading 1'],
  'notes.toolbar.h2': ['二级标题', 'Heading 2'],
  'notes.toolbar.h3': ['三级标题', 'Heading 3'],
  'notes.toolbar.bold': ['加粗 (Ctrl+B)', 'Bold (Ctrl+B)'],
  'notes.toolbar.italic': ['斜体 (Ctrl+I)', 'Italic (Ctrl+I)'],
  'notes.toolbar.strike': ['删除线', 'Strikethrough'],
  'notes.toolbar.code': ['行内代码', 'Inline code'],
  'notes.toolbar.quote': ['引用', 'Blockquote'],
  'notes.toolbar.ul': ['无序列表', 'Bullet list'],
  'notes.toolbar.ol': ['有序列表', 'Numbered list'],
  'notes.toolbar.todo': ['待办事项', 'To-do list'],
  'notes.toolbar.codeblock': ['代码块', 'Code block'],
  'notes.toolbar.table': ['表格', 'Table'],
  'notes.toolbar.hr': ['分割线', 'Divider'],
  'notes.toolbar.link': ['插入链接 (Ctrl+K)', 'Insert link (Ctrl+K)'],
  'notes.toolbar.image': ['插入图片（也可直接粘贴或拖入）', 'Insert image (paste or drop also works)'],

  // 占位文本
  'notes.ph.bold': ['加粗文本', 'bold text'],
  'notes.ph.italic': ['斜体文本', 'italic text'],
  'notes.ph.strike': ['删除线文本', 'strikethrough'],
  'notes.ph.code': ['代码', 'code'],
  'notes.ph.link': ['链接文字', 'link text'],
  'notes.ph.codeblock': ['在此输入代码', 'code here'],
  'notes.ph.quote': ['引用内容', 'quote'],
  'notes.ph.list': ['列表项', 'list item'],
  'notes.ph.tableHead': ['列', 'Header'],
  'notes.ph.tableCell': ['内容', 'Cell'],

  // 图片
  'notes.imageAdded': ['图片已插入', 'Image inserted'],
  'notes.imageNotImage': ['仅支持插入图片文件', 'Only image files are supported'],
  'notes.imageTooLarge': ['图片不能超过 {n} MB', 'Image must be smaller than {n} MB'],
  'notes.imageFailed': ['图片处理失败：{detail}', 'Failed to process image: {detail}'],
  'notes.imageSaveFailed': ['图片保存失败：{detail}', 'Failed to save image: {detail}'],
  'notes.imageAlt': ['图片', 'image'],

  // 保存错误
  'notes.storageFull': ['本地存储写入失败：{detail}', 'Failed to write local storage: {detail}'],

  // 种子笔记
  'notes.seedWelcomeTitle': ['欢迎使用 DevX 笔记', 'Welcome to DevX Notes'],
  'notes.seedGuideTitle': ['Markdown 语法速查', 'Markdown Cheat Sheet'],
  'notes.seedTodoTitle': ['本周待办', 'This Week To-dos'],
  'notes.seedGuideTag': ['指南', 'Guide'],
  'notes.seedTodoTag': ['待办', 'To-do'],
  'notes.seedIdeaTag': ['灵感', 'Idea'],
  'notes.seedWelcome': [
    `# 欢迎使用 DevX 笔记\n\n这是一款仿印象笔记的本地笔记工作区，**无需联网、即开即用**，所有数据都保存在本地数据目录（随应用数据一起持久化，重启不丢）。\n\n## 你可以用它做什么\n\n- **笔记本**：在左侧创建多个笔记本，按主题归类笔记\n- **标签**：给笔记打上多个彩色标签，随时按标签筛选\n- **Markdown 编辑**：支持标题、列表、待办、代码块、表格、引用等语法，可切换「编辑 / 分栏 / 预览」\n- **图片**：点击工具栏图片按钮、粘贴截图或拖拽图片到编辑器即可插入\n- **收藏与置顶**：重要笔记可加星标或置顶\n- **回收站**：删除的笔记会进入回收站，可随时还原或彻底删除\n- **导入导出**：支持导出 Markdown / HTML / 纯文本，以及 JSON 整库备份\n\n## 常用快捷键\n\n| 快捷键 | 功能 |\n| --- | --- |\n| Ctrl + N | 新建笔记 |\n| Ctrl + S | 立即保存 |\n| Ctrl + F | 搜索笔记 |\n| Ctrl + B | 加粗选中文本 |\n| Ctrl + I | 斜体选中文本 |\n| Ctrl + K | 插入链接 |\n\n> 提示：点击右上角的更多按钮可以复制 Markdown、创建副本或导出当前笔记。\n\n- [x] 熟悉界面布局\n- [ ] 新建一条自己的笔记\n- [ ] 尝试插入一张图片`,
    `# Welcome to DevX Notes\n\nA local, Evernote-style notes workspace — **no network required**, everything is stored in your local data directory and survives restarts.\n\n## What you can do\n\n- **Notebooks**: create notebooks on the left and organize notes by topic\n- **Tags**: add multiple colored tags to a note and filter by them anytime\n- **Markdown editing**: headings, lists, to-dos, code blocks, tables and quotes — switch between Edit / Split / Preview\n- **Images**: click the image button, paste a screenshot, or drop an image into the editor\n- **Favorites & pinning**: star important notes or pin them to the top\n- **Trash**: deleted notes go to the trash and can be restored or removed forever\n- **Import / Export**: export Markdown / HTML / plain text, or back up everything as JSON\n\n## Handy shortcuts\n\n| Shortcut | Action |\n| --- | --- |\n| Ctrl + N | New note |\n| Ctrl + S | Save now |\n| Ctrl + F | Search notes |\n| Ctrl + B | Bold selection |\n| Ctrl + I | Italic selection |\n| Ctrl + K | Insert link |\n\n> Tip: use the more button in the top-right corner to copy Markdown, duplicate or export the note.\n\n- [x] Get familiar with the layout\n- [ ] Create your own note\n- [ ] Try inserting an image`
  ],
  'notes.seedGuide': [
    `## 标题\n\n用 \`#\` 到 \`######\` 表示不同级别的标题。\n\n## 强调\n\n- **加粗**：\`**加粗**\`\n- *斜体*：\`*斜体*\`\n- ~~删除线~~：\`~~删除线~~\`\n- \`行内代码\`：用反引号包裹\n\n## 代码块\n\n\`\`\`rust\nfn main() {\n    println!("Hello, DevX Notes!");\n}\n\`\`\`\n\n## 引用与分割线\n\n> 引用适合用来摘录重要的话。\n\n---\n\n## 列表与待办\n\n1. 打开笔记工作区\n2. 新建一条笔记\n3. 开始记录\n\n- [ ] 未完成的事项\n- [x] 已完成的事项\n\n## 表格\n\n| 语法 | 效果 |\n| --- | --- |\n| \`# 标题\` | 大标题 |\n| \`**文字**\` | **加粗** |\n| \`[文字](https://example.com)\` | 链接 |`,
    `## Headings\n\nUse \`#\` to \`######\` for different heading levels.\n\n## Emphasis\n\n- **Bold**: \`**bold**\`\n- *Italic*: \`*italic*\`\n- ~~Strikethrough~~: \`~~strikethrough~~\`\n- \`Inline code\`: wrap with backticks\n\n## Code block\n\n\`\`\`rust\nfn main() {\n    println!("Hello, DevX Notes!");\n}\n\`\`\`\n\n## Quote & divider\n\n> Quotes are great for keeping a key line.\n\n---\n\n## Lists & to-dos\n\n1. Open the notes workspace\n2. Create a note\n3. Start writing\n\n- [ ] Something to do\n- [x] Something done\n\n## Table\n\n| Syntax | Result |\n| --- | --- |\n| \`# Title\` | Heading |\n| \`**text**\` | **Bold** |\n| \`[text](https://example.com)\` | Link |`
  ],
  'notes.seedTodo': [
    `## 本周待办\n\n- [ ] 整理本周的接口测试用例\n- [ ] 检查慢查询并补充索引\n- [ ] 回顾数据库备份策略\n- [x] 更新运维巡检记录\n\n> 完成后可以直接在预览里对照，或在编辑模式中把 \`[ ]\` 改成 \`[x]\`。\n\n## 备注\n\n- 灵感：把常用工具里的正则测试和 Cron 解析加进日常巡检脚本\n- 灵感：给团队写一份 Markdown 值班手册`,
    `## This week\n\n- [ ] Tidy up this week's API test cases\n- [ ] Review slow queries and add indexes\n- [ ] Revisit the database backup policy\n- [x] Update the ops checklist\n\n> Toggle \`[ ]\` to \`[x]\` in edit mode to mark items done.\n\n## Notes\n\n- Idea: add regex testing and cron parsing to the ops scripts\n- Idea: write a Markdown on-call handbook for the team`
  ]
}

export function tt(key, params) {
  const item = D[key]
  let text = item ? item[locale.value === 'en-US' ? 1 : 0] : key
  if (params) {
    text = String(text).replace(/\{(\w+)\}/g, (whole, name) =>
      Object.prototype.hasOwnProperty.call(params, name) ? String(params[name]) : whole)
  }
  return text
}

export const hasNoteText = (key) => Object.prototype.hasOwnProperty.call(D, key)
export function locPair(pair) {
  return Array.isArray(pair) ? pair[locale.value === 'en-US' ? 1 : 0] : String(pair ?? '')
}
