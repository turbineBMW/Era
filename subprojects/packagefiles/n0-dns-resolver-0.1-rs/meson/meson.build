# Replaces build.rs, which derives these cfgs from the enabled features.
tls = features.contains('transport-tls')
https_http1 = features.contains('transport-https-http1')
https_http2 = features.contains('transport-https-http2')
https = https_http1 or https_http2

cfgs = {
    'transport_tls': tls,
    'transport_https': https,
    'https_http1': https_http1,
    'https_http2': https_http2,
    'with_rustls': tls or https,
    'with_crypto_provider': features.contains('tls-ring') or features.contains(
        'tls-aws-lc-rs',
    ),
}

foreach name, enabled : cfgs
    extra_args += ['--check-cfg', f'cfg(@name@)']
    if enabled
        extra_args += ['--cfg', name]
    endif
endforeach
