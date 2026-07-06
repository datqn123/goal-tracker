const routes = new Map();
let onRoute = null;
let routeGeneration = 0;

export function register(name, handler) {
  routes.set(name, handler);
}

export function setRouteListener(fn) {
  onRoute = fn;
}

export function navigate(hash) {
  if (location.hash !== hash) location.hash = hash;
  else handleRoute();
}

export function createRouteGuard() {
  const generation = ++routeGeneration;
  return () => generation === routeGeneration;
}

export function start() {
  window.addEventListener("hashchange", handleRoute);
  handleRoute();
}

async function handleRoute() {
  const isCurrent = createRouteGuard();
  const { parseRoute } = await import("./format.js");
  const route = parseRoute(location.hash);
  if (onRoute) onRoute(route);
  const handler = routes.get(route.name) ?? routes.get("goals");
  if (handler) await handler(route, isCurrent);
}

export function currentRoute() {
  return import("./format.js").then((m) => m.parseRoute(location.hash));
}
