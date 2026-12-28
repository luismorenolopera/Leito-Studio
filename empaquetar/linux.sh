#!/bin/bash
# Arma los paquetes de Linux en dist/ a partir de target/release: el programa y sus plugins.
# Si existe herramientas/appimagetool (con su runtime), también arma el AppImage.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
rm -rf dist
arbol=dist/arbol
install -Dm755 target/release/leito-studio $arbol/bin/leito-studio
strip $arbol/bin/leito-studio
install -Dm644 target/release/libleito_lama.so "$arbol/lib/leito-studio/plugins/El Leito Lama.vst3"
install -Dm644 target/release/libleito_robot.so "$arbol/lib/leito-studio/plugins/Leito Robot.vst3"
strip "$arbol/lib/leito-studio/plugins/"*.vst3
install -Dm644 empaquetar/leito-studio.desktop $arbol/share/applications/leito-studio.desktop
install -Dm644 empaquetar/leito-studio.xml $arbol/share/mime/packages/leito-studio.xml
for n in 64 256 512; do
    install -Dm644 recursos/leito-$n.png $arbol/share/icons/hicolor/${n}x$n/apps/leito-studio.png
done
install -Dm644 recursos/leito.svg $arbol/share/icons/hicolor/scalable/apps/leito-studio.svg
install -Dm644 README.md $arbol/share/doc/leito-studio/README.md
python3 empaquetar/licencias.py $arbol/share/doc/leito-studio/LICENCIAS-DE-TERCEROS.txt

# tar.gz: para cualquier distribución.
nombre=leito-studio-$version-linux-x86_64
cp -r $arbol dist/$nombre
install -m755 empaquetar/instalar.sh dist/$nombre/instalar.sh
tar -C dist --owner=0 --group=0 -czf dist/$nombre.tar.gz $nombre

# .deb: Debian, Ubuntu, Mint y parecidas.
deb=dist/deb
mkdir -p $deb/DEBIAN $deb/usr
cp -r $arbol/. $deb/usr/
glibc=$(objdump -T $arbol/bin/leito-studio | grep -oE 'GLIBC_[0-9.]+' | sort -uV | tail -1 | cut -d_ -f2)
cat > $deb/DEBIAN/control <<FIN
Package: leito-studio
Version: $version
Architecture: amd64
Section: sound
Priority: optional
Maintainer: Luis Moreno <10764344+luismorenolopera@users.noreply.github.com>
Homepage: https://luismorenolopera.github.io/Leito-Studio/
Installed-Size: $(du -sk $deb/usr | cut -f1)
Depends: libc6 (>= $glibc), libgcc-s1, libasound2 | libasound2t64, libgl1, libegl1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0
Recommends: mesa-vulkan-drivers, xdg-desktop-portal, libwayland-client0, xwayland
Description: Estudio para hacer música
 Se trabaja con patrones, piano, arreglo y mezclador. Trae instrumentos y
 efectos propios, y carga plugins VST2 y VST3 de 64 bits para Linux.
FIN
dpkg-deb --root-owner-group --build $deb dist/leito-studio_${version}_amd64.deb

# AppImage: un solo archivo que se abre con doble clic.
if [ -x herramientas/appimagetool ]; then
    app=dist/Leito.AppDir
    mkdir -p $app/usr
    cp -r $arbol/. $app/usr/
    cp empaquetar/leito-studio.desktop $app/
    cp recursos/leito-256.png $app/leito-studio.png
    ln -s leito-studio.png $app/.DirIcon
    ln -s usr/bin/leito-studio $app/AppRun
    ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 herramientas/appimagetool --no-appstream --runtime-file herramientas/runtime-x86_64 $app dist/Leito_Studio-$version-x86_64.AppImage
fi
rm -rf $arbol $deb dist/$nombre dist/Leito.AppDir
(cd dist && sha256sum * > SHA256SUMS && cat SHA256SUMS)
echo "Necesita glibc $glibc o más nueva"
