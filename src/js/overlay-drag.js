export const COLLAPSED_DRAG_THRESHOLD_PX = 6;

export function isDragThresholdExceeded(start, point) {
  const dx = point.clientX - start.clientX;
  const dy = point.clientY - start.clientY;
  return dx * dx + dy * dy >= COLLAPSED_DRAG_THRESHOLD_PX ** 2;
}
