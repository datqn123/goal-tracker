export const EXPANDED_SIZE = { width: 360, height: 480 };
export const COLLAPSED_SIZE = { width: 48, height: 48 };

export const ENCOURAGEMENTS = [
  "Danh sách đã trống. Bạn đã hoàn thành một bước quan trọng.",
  "Xong việc rồi. Dành vài phút để nghỉ nhé.",
  "Nhịp độ hôm nay đang rất tốt.",
  "Một danh sách trống là một khoảng trống để tập trung hơn.",
  "Bạn đã giải phóng được thêm thời gian cho điều quan trọng.",
  "Hoàn thành từng việc nhỏ cũng là tiến bộ.",
  "Mọi việc đã xong. Hãy tận hưởng khoảng nghỉ ngắn.",
  "Bạn đã giữ đúng lời hứa với chính mình hôm nay.",
];

export function selectEncouragement(current, wasEmpty, isEmpty, random = Math.random) {
  if (!isEmpty) return null;
  if (wasEmpty && current) return current;
  return ENCOURAGEMENTS[Math.floor(random() * ENCOURAGEMENTS.length)];
}
