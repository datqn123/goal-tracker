import { el } from "../core/dom.js";
import { openModal, closeModal } from "./modal.js";
import { showError, showSuccess } from "./toast.js";
import { getReminderSettings, setReminderSettings } from "../services/settings.js";

export async function openSettingsModal() {
  let settings;
  try {
    settings = await getReminderSettings();
  } catch (err) {
    showError(err.message ?? "Không tải được cài đặt");
    return;
  }

  const reminderCb = el("input", { type: "checkbox", className: "settings-form__checkbox" });
  reminderCb.checked = Boolean(settings.missedDayReminderEnabled);
  const autoCb = el("input", { type: "checkbox", className: "settings-form__checkbox" });
  autoCb.checked = Boolean(settings.autostartEnabled);

  const save = async () => {
    try {
      await setReminderSettings({
        missedDayReminderEnabled: reminderCb.checked,
        autostartEnabled: autoCb.checked,
      });
      closeModal();
      showSuccess("Đã lưu cài đặt");
    } catch (err) {
      showError(err.message ?? "Không lưu được cài đặt");
    }
  };

  openModal(
    "Cài đặt",
    el("div", { className: "settings-form" }, [
      el("label", { className: "settings-form__row" }, [
        reminderCb,
        el("span", { text: "Nhắc khi bỏ lỡ ngày (toast khi mở máy)" }),
      ]),
      el("label", { className: "settings-form__row" }, [
        autoCb,
        el("span", { text: "Chạy cùng Windows" }),
      ]),
      el("p", {
        className: "settings-form__hint",
        text: "Tối đa một nhắc mỗi ngày nếu hôm qua còn mục tiêu chưa hoàn thành.",
      }),
      el("div", { className: "modal__actions" }, [
        el("button", {
          className: "btn btn--ghost",
          type: "button",
          text: "Hủy",
          onClick: () => closeModal(),
        }),
        el("button", {
          className: "btn btn--primary",
          type: "button",
          text: "Lưu",
          onClick: save,
        }),
      ]),
    ]),
  );
}
