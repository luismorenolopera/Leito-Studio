#!/bin/sh
# Instala Leito Studio solo para tu usuario, sin sudo. Con --quitar lo desinstala.
set -e
cd "$(dirname "$0")"
datos="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin"
if [ "$1" = "--quitar" ]; then
    rm -f "$bin/leito-studio" "$datos/applications/leito-studio.desktop" "$datos/mime/packages/leito-studio.xml" \
        "$datos/icons/hicolor/"*"/apps/leito-studio."*
    rm -rf "$HOME/.local/lib/leito-studio"
    echo "Leito Studio se desinstaló. Tus proyectos siguen donde los guardaste."
else
    install -Dm755 bin/leito-studio "$bin/leito-studio"
    mkdir -p "$datos" "$HOME/.local/lib/leito-studio"
    cp -r lib/leito-studio/plugins "$HOME/.local/lib/leito-studio/"
    cp -r share/icons share/mime "$datos/"
    mkdir -p "$datos/applications"
    sed "s|^Exec=leito-studio|Exec=\"$bin/leito-studio\"|" share/applications/leito-studio.desktop > "$datos/applications/leito-studio.desktop"
    echo "Listo: busca Leito Studio en tu menú de aplicaciones, o ejecuta $bin/leito-studio"
fi
update-mime-database "$datos/mime" 2>/dev/null || true
update-desktop-database "$datos/applications" 2>/dev/null || true
