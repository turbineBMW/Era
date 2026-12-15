clean:
    rm build -rf

install-dependencies:
    meson subprojects download
    rm subprojects/clepsydre/builddir -rf
    cd subprojects/clepsydre && meson setup builddir --prefix=/usr --libdir=lib/x86_64-linux-gnu -Dlibclepsydre=true -Dintrospection=true -Dvapi=true -Ddocumentation=true
    meson install -C subprojects/clepsydre/builddir
    rm subprojects/clepsydre-eds/builddir -rf
    cd subprojects/clepsydre-eds && meson setup builddir --prefix=/usr --libdir=lib/x86_64-linux-gnu -Dlibclepsydre-eds=true -Dintrospection=true -Dvapi=true -Ddocumentation=true
    meson install -C subprojects/clepsydre-eds/builddir

# release:
#     meson setup build-dist -Dcalendar-backend=flathub-release-set -Dplatform=flatpak -Drelease-type=stable
#     meson dist -C build-dist/
#     curl --header "PRIVATE-TOKEN: <token>" \
#         --upload-file build-dist/./meson/meson.py-dist/era-0.4.0.tar.xz \
#         "https://gitlab.gnome.org/api/v4/projects/36105/packages/generic/era/0.4.0/era-0.4.0.tar.xz"
