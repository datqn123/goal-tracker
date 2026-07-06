import { renderGoalForm } from "../components/goal-form.js";
import { openModal, closeModal } from "../components/modal.js";
import { updateGoal } from "../services/goals.js";
import { showError, showSuccess } from "../components/toast.js";

export function openGoalEditModal(goal, { onUpdated }) {
  let error = null;

  const showForm = () => {
    const form = renderGoalForm({
      error,
      submitLabel: "Cập nhật",
      initialValues: goal,
      onCancel: closeModal,
      onSubmit: async (input) => {
        try {
          await updateGoal(goal.id, input);
          closeModal();
          showSuccess("Đã cập nhật mục tiêu");
          if (onUpdated) await onUpdated();
        } catch (err) {
          error = err.message;
          showError(error);
          showForm();
        }
      },
    });
    openModal("Sửa mục tiêu", form);
  };

  showForm();
}
