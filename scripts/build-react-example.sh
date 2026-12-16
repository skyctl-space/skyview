#!/bin/bash
# Bundle the React wrapper example (type-checked against sky-view.d.ts) into examples/react/bundle.js
set -e
cd "$(dirname "$0")/.."
node_modules/.bin/tsc --noEmit --jsx react-jsx --strict --skipLibCheck --target es2020 --module esnext --moduleResolution bundler --lib es2020,dom examples/react/main.tsx
node_modules/.bin/esbuild examples/react/main.tsx --bundle --minify --format=esm --jsx=automatic --target=es2020 --define:process.env.NODE_ENV='"production"' --external:../pkg/sky-view.js --outfile=examples/react/bundle.js
echo "react example bundle raw $(wc -c < examples/react/bundle.js) gzip $(gzip -9 -c examples/react/bundle.js | wc -c) (React itself is in it)"
