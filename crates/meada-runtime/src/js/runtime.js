import { createLoaderApi } from "./loader.js";
import { createScraper } from "./scraper.js";

const { core } = Deno;

function argsToMessage(...args) {
  return args.map((arg) => JSON.stringify(arg)).join(" ");
}

globalThis.console = {
  log: (...args) => {
    core.print(`[out]: ${argsToMessage(...args)}\n`, false);
  },
  error: (...args) => {
    core.print(`[err]: ${argsToMessage(...args)}\n`, true);
  },
};

globalThis.meada = {
  log: (message) => core.ops.op_log(message),
  ping: () => core.ops.op_ping(),
  scraper: createScraper(core.ops),
  loader: createLoaderApi(core.ops),
};
