import { renderGoalForm } from "../components/goal-form.js";
import { openModal, closeModal } from "../components/modal.js";
import { createGoal } from "../services/goals.js";
import { goalTickPath } from "../core/format.js";
import { navigate } from "../core/router.js";
import { showError, showSuccess } from "../components/toast.js";

export async function mountGoalCreate({ onCreated }) {
  let error = null;

  const showForm = () => {
    const form = renderGoalForm({
      error,
      onCancel: () => {
        closeModal();
        history.back();
      },
      onSubmit: async (input) => {
        try {
          const goal = await createGoal(input);
          closeModal();
          showSuccess("Đã tạo mục tiêu");
          if (onCreated) await onCreated();
          navigate(goalTickPath(goal.id));
        } catch (err) {
          error = err.message;
          showError(error);
          showForm();
        }
      },
    });
    openModal("Tạo mục tiêu mới", form);
  };

  showForm();
}
