cpu_family = host_machine.cpu_family()
# build.rs only writes feature_cfg.rs for architectures that include it.
if ['aarch64', 'x86', 'x86_64'].contains(cpu_family)
    # Run the crate's generator: the recognized features depend on rustc.
    generator = executable(
        'cpufeatures-build-script',
        '../build.rs',
        native: true,
        override_options: ['rust_std=2024'],
    )
    extra_deps += declare_dependency(
        sources: custom_target(
            output: 'feature_cfg.rs',
            command: generator,
            env: {
                'CARGO_CFG_TARGET_ARCH': cpu_family,
                'OUT_DIR': meson.current_build_dir(),
                'RUSTC': meson.get_compiler('rust').cmd_array()[0],
            },
        ),
    )
endif
