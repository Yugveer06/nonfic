# nonfic playground

Compares [nonfic](../README.md) with reducing each line on its own (LTTB). Drag the curtain to switch between the two, or drag the chart to change the data.

Build the package once, then start the playground, from the repository root in Bash:

```sh
npm ci --prefix packages/nonfic
bash scripts/build-wasm.sh web packages/nonfic/src/wasm
npm run build --prefix packages/nonfic
npm ci --prefix playground
npm run dev --prefix playground
```

`npm test --prefix playground` checks the LTTB baseline and the code that counts errors.
