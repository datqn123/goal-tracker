import { el } from "../core/dom.js";
import { formatDateVi } from "../core/format.js";

export function renderRecentNotes(logs) {
  const withNotes = (logs ?? [])
    .filter((l) => l.note?.trim())
    .sort((a, b) => b.logDate.localeCompare(a.logDate))
    .slice(0, 5);

  const list = el("div", { className: "recent-notes" });
  if (withNotes.length === 0) {
    list.append(el("p", { className: "recent-notes__empty", text: "Chưa có ghi chú nào trong tháng này." }));
    return el("div", { className: "card" }, [
      el("div", { className: "card__title", text: "GHI CHÚ GẦN ĐÂY" }),
      list,
    ]);
  }

  for (const log of withNotes) {
    list.append(el("div", { className: "recent-notes__item" }, [
      el("span", { className: "recent-notes__date", text: formatDateVi(log.logDate) }),
      el("p", { className: "recent-notes__text", text: log.note }),
    ]));
  }

  return el("div", { className: "card" }, [
    el("div", { className: "card__title", text: "GHI CHÚ GẦN ĐÂY" }),
    list,
  ]);
}
