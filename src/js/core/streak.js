export function streakTier(days) {
  const n = Math.max(0, Number(days) || 0);
  if (n >= 365) return 5;
  if (n >= 100) return 4;
  if (n >= 30) return 3;
  if (n >= 7) return 2;
  if (n >= 1) return 1;
  return 0;
}

export function streakTierLabel(tier) {
  const labels = ["Tắt lửa", "Khởi đầu", "Bốc cháy", "Rực lửa", "Bất bại", "Huyền thoại"];
  return labels[tier] ?? labels[0];
}
