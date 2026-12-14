include_guard(GLOBAL)

function(snow_shot_release_translation_catalogs target catalog_dir output_dir output_variable)
    set(_qt_translation_dir "${QT_INTERNAL_ABSOLUTE_TRANSLATIONS_DIR}")
    if(_qt_translation_dir STREQUAL "")
        set(_qt_translation_dir "${QT6_INSTALL_PREFIX}/${QT6_INSTALL_TRANSLATIONS}")
    endif()
    if(NOT EXISTS "${_qt_translation_dir}/qtbase_zh_CN.qm")
        message(FATAL_ERROR
            "The selected Qt kit is missing qtbase_zh_CN.qm. "
            "Build/install the qttranslations module to preserve stock-dialog translations.")
    endif()

    # The release ships a single Simplified Chinese application catalog. Qt
    # widgets already use English source text, so English falls back to the
    # source strings without loading a translator and needs no embedded catalog.
    qt_add_lrelease(
        TS_FILES "${catalog_dir}/snow_shot_zh_CN.ts"
        LRELEASE_TARGET ${target}_localized
        QM_FILES_OUTPUT_VARIABLE _localized_qm_files
        QM_OUTPUT_DIRECTORY "${output_dir}"
        MERGE_QT_TRANSLATIONS
        QT_TRANSLATION_CATALOGS qtbase
        OPTIONS -fail-on-unfinished)
    add_custom_target(${target} ALL)
    add_dependencies(${target} ${target}_localized)
    set(${output_variable} ${_localized_qm_files} PARENT_SCOPE)
endfunction()