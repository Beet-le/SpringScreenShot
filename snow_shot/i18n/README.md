# Snow Shot translations

Edit the Qt Linguist `.ts` catalogs in the feature directories. Each feature has
a single `zh_CN` catalog. English is the source language: untranslated or
English-source messages fall back to their source text without occupying a
catalog, so no `en_US` catalog is shipped.

Use sentence case for all English UI text: capitalize the first word of each
sentence and lowercase other ordinary words. Preserve acronyms, proper names,
official system setting names, keyboard key names, and unit symbols (for example,
`API`, `Snow Shot`, `macOS`, `System Settings`, `Ctrl`, `px`, and `mm`).

User-visible messages do not end with a sentence-ending period (`.` or `。`). Keep
punctuation between sentences and ellipses that indicate an ongoing operation.

## UI terminology

Use the Simplified Chinese feature names as the semantic reference. Check the
action and its implementation before changing a translation; for example, system
audio capture does not enable or disable a speaker device. Use these names across
menus, settings, tooltips, accessibility text, and status messages:

| 简体中文 | English |
| --- | --- |
| 图像 | Image |
| 截图 | Screenshot |
| 上一次截图选区 | Last screenshot selection |
| 滚动截图 | Scrolling screenshot |
| 固定到屏幕 | Pin to screen |
| 固定到屏幕管理 | Pin to screen management |
| 图像编辑 | Image editing |
| 图像拼接 | Image stitching |
| 图像分割 | Image splitting |
| 文本识别 | Text recognition |
| 默认在原图上显示翻译结果 | Show translation on the original image by default |
| 屏幕录制 | Screen recording |
| 上一次录制区域 | Previous recording area |
| 下一次录制区域 | Next recording area |
| 系统音频 | System audio |
| 全局快捷键 | Global shortcuts |
| 悬浮工具栏 | Floating toolbar |
| 序号 | Sequence number |
| 画笔 | Brush |
| 保存为文件 | Save as file |
| 历史记录 | History |
| 选区 | Selection |
| 上一次选区 | Last selection |
| 恢复上一次选区 | Restore last selection |
| 恢复下一次选区 | Restore next selection |
| 字体大小 | Font size |
| 渲染 | Rendering |

Use `Last selection` for the area used in the last screenshot. In Chinese, use
`上一次` and `下一次` when navigating the history of screenshot selections or
recording areas. Keep `Previous selection type` for cycling through selection types.

Use `Stitch images` for the stitching action and `Image stitching` for the feature
or window title. Keep official operating-system setting names and keyboard key
names as published by the platform. Stable IDs, configuration keys, and protocol
values are independent of UI wording and must not be renamed with these labels.

`modules.json` assigns each Qt translation context to exactly one feature. Keep
the same context and source text when moving messages between files: catalog
paths are not part of Qt's translation lookup key. New contexts must be assigned
explicitly; an unassigned context fails extraction before any source catalog is
written. Empty feature catalogs are retained so every feature keeps its catalog.

## Updating translations

After changing translatable C++ strings, use the existing target:

```powershell
cmake --build --preset build-windows-msvc-debug --target snow_shot_update_translations
```

The target merges the current feature catalogs into temporary files, runs Qt
`lupdate` against the complete application source targets, then distributes the
result back to the feature catalogs. Qt retains responsibility for extraction,
translation reuse, plural handling, and obsolete-message removal. If extraction
reports an unassigned context, add it to `modules.json` and rerun the target.

Fill all unfinished translations in the catalog, preserving `%1`, `%n`,
and other Qt placeholders. Qt Linguist can open each feature catalog directly.
Then validate and compile:

```powershell
python snow_shot/scripts/translation_catalogs.py check
cmake --build --preset build-windows-msvc-debug --target snow_shot_release_translations
ctest --preset test-windows-msvc-debug -R '^snow-shot-(translation-catalog|language-manager)-tests$'
```

Build `snow-shot-language-manager-tests` before running its CTest entry if it is
not already built. The catalog tooling tests require only the Python standard
library and can also run directly:

```powershell
python snow_shot/tests/translation_catalog_tests.py
```

Catalogs use stable context/message ordering, LF line endings, and no source
locations. Moving code or changing line numbers therefore does not modify
translations. This means Qt Linguist's source-location navigation is unavailable;
search for the context or source string in the repository instead. Unchanged
catalogs are not rewritten, including their modification times.

## Build and runtime

`cmake/SnowShotTranslations.cmake` merges feature catalogs into
`build/<preset>/snow_shot/i18n/merged/`. One shared `lrelease` rule compiles them,
merges Qt's own translations, and retains `-fail-on-unfinished`. Applications and
tests embed the existing `:/i18n/snow_shot_<locale>.qm` resources, so language
discovery and switching require no special handling for feature catalogs.

Only the application-wide update target extracts strings. Test executables
consume the complete catalogs and do not have separate update targets that could
remove messages outside their partial source lists. The global Qt
`update_translations` target also runs the complete merge/extract/split workflow.

Generated aggregate `.ts` and `.qm` files belong in the build directory and must
not be committed. Do not run `lupdate` against all feature catalogs directly:
that would copy the whole application's messages into every feature file.

To reassign an existing context, first run `translation_catalogs.py merge` with
`--output-dir` pointing to a temporary build directory, change its assignment in
`modules.json`, then run `translation_catalogs.py split` with `--input-dir`
pointing to that directory. The script checks for missing files, incorrect
ownership, duplicate keys, and language coverage; the `check` command also
verifies completeness, placeholders, and canonical format.

Ant Design Qt maintains its smaller catalogs independently under
`ant_design_qt/packages/ant_design_qt/i18n/`.
