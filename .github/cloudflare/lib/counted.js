// Soubor webu, u kterého se počítá, kolikrát si ho program vyžádal. Když počítání selže, soubor se vydá stejně.
import { count } from "./counts.js";

export const counted = (name) => async ({ request, env, next, waitUntil }) => {
  const res = await next();
  if (request.method === "GET" && res.status === 200) waitUntil(count(env.SOUBORY, name));
  return res;
};
