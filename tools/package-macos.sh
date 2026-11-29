#!/bin/sh
# Build a universal (Intel + Apple Silicon) DirtRunner.app and zip it for sending to someone.
# Needs both Rust targets:  rustup target add x86_64-apple-darwin aarch64-apple-darwin
# Usage: tools/package-macos.sh [icon.png]      -> dist/DirtRunner-mac.zip
set -e
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=10.15
T="${CARGO_TARGET_DIR:-target}"
if [ -z "$SKIP_BUILD" ]; then
    # keep the build machine's directories (and with them the user name) out of the binary's panic messages
    REMAP="--remap-path-prefix=$HOME=/home --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=/rustup --remap-path-prefix=$(pwd)=."
    [ -n "$CARGO_TARGET_DIR" ] && REMAP="$REMAP --remap-path-prefix=$CARGO_TARGET_DIR=/target"
    export RUSTFLAGS="$RUSTFLAGS $REMAP"
    cargo build --release --target x86_64-apple-darwin
    cargo build --release --target aarch64-apple-darwin
fi

OUT=dist/mac
APP="$OUT/DirtRunner/DirtRunner.app"
rm -rf "$OUT"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create "$T/x86_64-apple-darwin/release/dirtrunner" "$T/aarch64-apple-darwin/release/dirtrunner" -output "$APP/Contents/MacOS/dirtrunner"
chmod +x "$APP/Contents/MacOS/dirtrunner"

# icon (optional): any square-ish PNG
if [ -n "$1" ] && [ -f "$1" ]; then
    ICONSET="$OUT/icon.iconset"
    mkdir -p "$ICONSET"
    for s in 16 32 128 256 512; do
        sips -z $s $s "$1" --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
        d=$((s * 2))
        sips -z $d $d "$1" --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
    done
    iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/dirtrunner.icns"
    rm -rf "$ICONSET"
fi

cat > "$APP/Contents/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Dirt Runner</string>
    <key>CFBundleDisplayName</key><string>Dirt Runner</string>
    <key>CFBundleIdentifier</key><string>dev.dirtrunner.game</string>
    <key>CFBundleExecutable</key><string>dirtrunner</string>
    <key>CFBundleIconFile</key><string>dirtrunner</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.1</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>LSMinimumSystemVersion</key><string>10.15</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.simulation-games</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key><false/>
</dict>
</plist>
EOF

# ad-hoc signature: required on Apple Silicon, harmless on Intel
codesign --force --deep -s - "$APP"

cat > "$OUT/DirtRunner/Как запустить.txt" <<'EOF'
DIRT RUNNER — как запустить на Mac

1. Распакуй архив (двойной щелчок), получится папка DirtRunner.
2. Первый запуск: щёлкни по DirtRunner ПРАВОЙ кнопкой (или с зажатым Control) -> «Открыть» -> ещё раз «Открыть».
   Так нужно один раз, потому что игра не из App Store. Дальше запускается обычным двойным щелчком.

   Если macOS всё равно не пускает (новые версии системы):
   Системные настройки -> Конфиденциальность и безопасность -> внизу «Всё равно открыть».

   Запасной способ — одна команда в Терминале (перетащи DirtRunner в окно Терминала вместо <путь>):
       xattr -dr com.apple.quarantine <путь> ; open <путь>

Первые секунды экран тёмный — игра строит мир и текстуры, это нормально.

УПРАВЛЕНИЕ
  W / S        газ / тормоз и задний ход
  A / D        руль
  Пробел       ручник
  G            полный привод (6x6)
  F            блокировка дифференциалов
  Q / E        режим коробки: пониженная <- авто -> повышенная
  U            закрепить / отпустить груз в кузове
  J            прицепить / отцепить прицеп (сдай задом к дышлу)
  N            включить / выключить дождь
  K            трассировка лучей: выкл / отражения / + тени (низк.) / + тени (выс.) (только на Mac с чипом M3 и новее)
  X            лебёдка
  C            камера (снаружи, кабина, бампер, колесо)
  Мышь         осмотреться, колёсико — приблизить
  L            фары
  T / Y        время суток
  R            поставить машину на колёса
  Backspace    вернуться в деревню и починиться
  B            починить
  H            подсказка, F11 — оконный режим
  Esc          пауза и меню (там же «RENDER SCALE» — уменьши, если тормозит)

ЗАДАНИЯ: вверху экрана написано, куда везти груз, стрелка показывает направление,
на месте стоит столб света. Заедь в круг и остановись — груз выгрузят или погрузят.

Застряла в грязи: включи G и F, держи газ; не помогает — лебёдка (X) или R.
EOF

rm -f dist/DirtRunner-mac.zip
ditto -c -k --norsrc --keepParent "$OUT/DirtRunner" dist/DirtRunner-mac.zip
echo "dist/DirtRunner-mac.zip ready ($(du -h dist/DirtRunner-mac.zip | cut -f1))"
