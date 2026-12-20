# Replaces build.rs for the bundled SQLite with the unlock_notify feature.
configure_file(
    input: '../sqlite3/bindgen_bundled_version.rs',
    output: 'bindgen.rs',
    copy: true,
)

c_args = [
    '-DSQLITE_CORE',
    '-DSQLITE_DEFAULT_FOREIGN_KEYS=1',
    '-DSQLITE_ENABLE_API_ARMOR',
    '-DSQLITE_ENABLE_COLUMN_METADATA',
    '-DSQLITE_ENABLE_DBSTAT_VTAB',
    '-DSQLITE_ENABLE_FTS3',
    '-DSQLITE_ENABLE_FTS3_PARENTHESIS',
    '-DSQLITE_ENABLE_FTS5',
    '-DSQLITE_ENABLE_JSON1',
    '-DSQLITE_ENABLE_LOAD_EXTENSION=1',
    '-DSQLITE_ENABLE_RTREE',
    '-DSQLITE_ENABLE_STAT4',
    '-DSQLITE_SOUNDEX',
    '-DSQLITE_THREADSAFE=1',
    '-DSQLITE_USE_URI',
    '-DHAVE_USLEEP=1',
    '-DHAVE_ISNAN',
    '-D_POSIX_THREAD_SAFE_FUNCTIONS',
    '-DHAVE_LOCALTIME_R',
    '-DSQLITE_ENABLE_UNLOCK_NOTIFY',
]

if host_machine.system() == 'android'
    c_args += '-DSQLITE_TEMP_STORE=3'
endif

add_languages('c', native: false)
sqlite3_lib = static_library(
    'sqlite3',
    '../sqlite3/sqlite3.c',
    c_args: c_args,
    install: false,
)

extra_args += ['-l', 'static=sqlite3', '-L', meson.current_build_dir()]
extra_deps += declare_dependency(link_whole: sqlite3_lib)
