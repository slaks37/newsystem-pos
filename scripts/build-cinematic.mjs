import { copyFile, mkdir } from 'node:fs/promises';
import { build } from 'esbuild';

const output = 'apps/web/dist/site/journey';
await mkdir(output, { recursive: true });
await build({
  entryPoints: {
    journey: 'apps/web/cinematic/journey.js',
    analytics: 'apps/web/cinematic/analytics.js',
    preview: 'apps/web/cinematic/preview.js',
  },
  outdir: output,
  entryNames: '[name]',
  chunkNames: 'chunks/[name]-[hash]',
  bundle: true,
  splitting: true,
  format: 'esm',
  target: 'es2022',
  minify: true,
  legalComments: 'linked',
});
await copyFile('node_modules/three/LICENSE', output + '/THREE-LICENSE.txt');
