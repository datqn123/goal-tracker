export class ApiError extends Error {
  constructor(message) {
    super(message);
    this.name = "ApiError";
  }
}

export async function invoke(cmd, args = {}) {
  try {
    const { invoke: tauriInvoke } = window.__TAURI__.core;
    return await tauriInvoke(cmd, args);
  } catch (err) {
    throw new ApiError(typeof err === "string" ? err : err?.message ?? "Lỗi không xác định");
  }
}
