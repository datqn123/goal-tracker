import { renderGoalForm } from "../components/goal-form.js";
import { openModal, closeModal } from "../components/modal.js";
import { createGoal } from "../services/goals.js";
import { showError, showSuccess } from "../components/toast.js";

export async function mountReadingCreate({ onCreated, onCancel }) {
  let error = null;

  const showForm = () => {
    const form = renderGoalForm({
      error,
      submitLabel: "Thêm sách",
      showTargetMinutesTotal: true,
      targetMinutesLabel: "Mục tiêu tổng (phút)",
      onCancel: () => {
        closeModal();
        if (onCancel) onCancel();
      },
      onSubmit: async (input) => {
        try {
          const goal = await createGoal({
            ...input,
            category: "reading",
            targetMinutesTotal: input.targetMinutesTotal ?? null,
          });
          closeModal();
          showSuccess("Đã thêm sách");
          if (onCreated) await onCreated(goal.id);
        } catch (err) {
          error = err.message;
          showError(error);
          showForm();
        }
      },
    });
    openModal("Thêm sách", form);
  };

  showForm();
}

