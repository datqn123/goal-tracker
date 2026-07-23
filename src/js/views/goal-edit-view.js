import { renderGoalForm } from "../components/goal-form.js";
import { openModal, closeModal } from "../components/modal.js";
import { getGoal, updateGoal } from "../services/goals.js";
import { showError, showSuccess } from "../components/toast.js";

export async function openGoalEditModal(goal, { onUpdated }) {
  let error = null;
  let initialValues = goal;

  try {
    // GoalSummary from the sidebar lacks reminder fields — load the full Goal
    // so save cannot overwrite reminderEnabled/reminderTime with form defaults.
    initialValues = await getGoal(goal.id);
  } catch (err) {
    showError(err?.message ?? String(err));
    return;
  }

  const showForm = () => {
    const form = renderGoalForm({
      error,
      submitLabel: "Cập nhật",
      initialValues,
      onCancel: closeModal,
      onSubmit: async (input) => {
        try {
          await updateGoal(initialValues.id, input);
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
